//! Projects, time entries, their tickets, the Done tickets tray and Log work.
//!
//! All methods are owner-scoped and use bound parameters only. Records are
//! soft-deleted. Creation order is the UUID v7 id order.
//!
//! The tray's roll-up entry (`time_entries.source = 'tray'`, one per day) is kept
//! in step with the tray inside the same transaction as every tray change; its
//! minutes and tickets come from the tray (see `shiftbook_core::tray`), while
//! its title, project and notes stay editable.

use shiftbook_core::canvas::CardKind;
use shiftbook_core::capture::Capture;
use shiftbook_core::dates::{add_days, format_date, format_timestamp, parse_date};
use shiftbook_core::drafts::newer_text;
use shiftbook_core::error::CoreError;
use shiftbook_core::ids::{
    NoteId, OwnerId, ProjectId, RecurringTaskId, TicketId, TimeEntryId, TimesheetCodeId, TrayItemId,
};
use shiftbook_core::items::back_dated;
use shiftbook_core::minutes::{Minutes, MAX_ENTRY_MINUTES};
use shiftbook_core::model::{EntryTarget, Project, TargetType, Ticket, TimeEntry, TrayItem};
use shiftbook_core::notes::{goes_on_ticket, jot_to_entry, note_into_notepad};
use shiftbook_core::prefs::next_project_color;
use shiftbook_core::quicklog::{
    plan_add_time, plan_quick_log, AddTimePlan, DayEntry, PastUse, QuickLogPlan,
};
use shiftbook_core::reshape::{check_split, merge, MergePart};
use shiftbook_core::samework::{same_work, same_work_target, SameWork, WorkLine, SAME_WORK_DAYS};
use shiftbook_core::tickets::add_tickets;
use shiftbook_core::timeoff::TIME_OFF_TITLE;
use shiftbook_core::tray::{
    carried_open, clean_tray_note, new_tray_tickets, plan_rollups, snoozed_until,
    validate_tray_minutes, RollupAction, DEFAULT_TRAY_MINUTES, NEW_TICKET_DONE, TRAY_ENTRY_TITLE,
};
use shiftbook_core::validate::{
    clean_notes, validate_color, validate_project, validate_time_entry,
};
use sqlx::sqlite::{SqliteConnection, SqliteRow};
use sqlx::Row;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::error::StorageError;
use crate::items::{
    item_for_number, newest_day, refresh_item, refresh_items_of, set_item_done, set_item_home,
    set_item_note, ticket_item, tray_row_item,
};
use crate::repo::{now_text, parse_opt_ts, parse_ts, parse_uuid, u32_from, Result};
use crate::SqliteStore;

/// `time_entries.source` for a day's tray roll-up.
pub const SOURCE_TRAY: &str = "tray";

/// An entry with its live tickets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRecord {
    /// The entry.
    pub entry: TimeEntry,
    /// Its tickets, in the order they were added.
    pub tickets: Vec<Ticket>,
    /// True for the day's tray roll-up entry.
    pub is_tray: bool,
}

/// Where a split's second part goes (see [`SqliteStore::split_entry`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SplitHome {
    /// The same project, or repeating thing, as the first part.
    Same,
    /// This project, or none.
    Project(Option<ProjectId>),
}

/// A split's second part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SplitSecond {
    /// What it is called.
    pub description: String,
    /// What it counts under.
    pub home: SplitHome,
}

/// A merge that was made, with what it takes to undo it (see
/// [`SqliteStore::merge_entries`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeDone {
    /// The kept entry, as it is now.
    pub entry: EntryRecord,
    /// The tickets that moved over from the other entry.
    pub moved: Vec<TicketId>,
    /// The kept entry's time before.
    pub minutes_before: Minutes,
    /// The kept entry's notepad before.
    pub notes_before: Option<String>,
}

/// The editable parts of an entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryInput {
    /// The day.
    pub date: Date,
    /// Minutes (ignored on update of a tray entry).
    pub minutes: Minutes,
    /// What I worked on.
    pub description: String,
    /// Project, or none.
    pub project: Option<ProjectId>,
    /// The repeating thing it belongs to, when it has no project (round 15).
    pub recurring: Option<RecurringTaskId>,
    /// Category list value.
    pub category: Option<String>,
    /// Notes / next step.
    pub next_step: Option<String>,
    /// Timesheet code override.
    pub timesheet_code_id: Option<TimesheetCodeId>,
}

impl EntryInput {
    /// What the entry is logged against: its project, else its repeating thing.
    pub fn target(&self) -> EntryTarget {
        match (self.project, self.recurring) {
            (Some(p), _) => EntryTarget::Project(p),
            (None, Some(r)) => EntryTarget::Recurring(r),
            (None, None) => EntryTarget::None,
        }
    }
}

/// Changes to an entry: only the parts that are set change, so an old copy on a screen never
/// puts back something changed since (round 28). The notepad has its own save,
/// [`SqliteStore::set_entry_notes`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EntryChanges {
    /// The day.
    pub date: Option<Date>,
    /// Minutes (ignored on a tray entry).
    pub minutes: Option<Minutes>,
    /// What I worked on.
    pub description: Option<String>,
    /// Project, or none.
    pub project: Option<Option<ProjectId>>,
    /// The repeating thing it belongs to.
    pub recurring: Option<Option<RecurringTaskId>>,
    /// Category list value.
    pub category: Option<Option<String>>,
    /// Timesheet code override.
    pub timesheet_code_id: Option<Option<TimesheetCodeId>>,
}

impl EntryChanges {
    /// The entry as it should be: `now` with these changes on it.
    fn onto(&self, now: &TimeEntry) -> EntryInput {
        let c = self.clone();
        let (project, recurring) = match now.target {
            EntryTarget::Project(p) => (Some(p), None),
            EntryTarget::Recurring(r) => (None, Some(r)),
            _ => (None, None),
        };
        EntryInput {
            date: c.date.unwrap_or(now.date),
            minutes: c.minutes.unwrap_or(now.minutes),
            description: c.description.unwrap_or_else(|| now.description.clone()),
            project: c.project.unwrap_or(project),
            recurring: c.recurring.unwrap_or(recurring),
            category: c.category.unwrap_or_else(|| now.category.clone()),
            next_step: now.next_step.clone(),
            timesheet_code_id: c.timesheet_code_id.unwrap_or(now.timesheet_code_id),
        }
    }
}

/// Refuse to write `new` over text the screen never showed. `was` is the text it started from;
/// `None` writes whatever is there.
pub(crate) fn not_newer(was: Option<&str>, stored: Option<&str>, new: &str) -> Result<()> {
    match was {
        Some(was) if newer_text(was, stored.unwrap_or_default(), new) => {
            Err(StorageError::TextChanged)
        }
        _ => Ok(()),
    }
}

/// The editable parts of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectInput {
    /// Name.
    pub name: String,
    /// Colour `#rrggbb`.
    pub color: Option<String>,
    /// Default timesheet code.
    pub default_timesheet_code_id: Option<TimesheetCodeId>,
    /// Archived.
    pub archived: bool,
}

/// What Log work did (see [`SqliteStore::quick_log`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuickLogged {
    /// The entry made or added to; for ticket lines, the roll-up entry that counts them.
    pub entry: EntryRecord,
    /// True when `entry` was made by this (not for a roll-up).
    pub made: bool,
    /// The ticket lines the time went on, when it went there.
    pub lines: Vec<LoggedLine>,
}

/// A ticket line Log work put time on, with what Undo needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedLine {
    /// The line.
    pub id: TrayItemId,
    /// Its ticket.
    pub ticket: String,
    /// Its minutes before, or `None` when the line is new.
    pub before: Option<Minutes>,
    /// Its minutes now.
    pub minutes: Minutes,
}

/// One day's tray and its roll-up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayDay {
    /// The day.
    pub date: Date,
    /// Tray tickets in the order they were pasted.
    pub items: Vec<TrayItem>,
    /// The plain "Tickets" roll-up entry, if any ticket has no project.
    pub entry_id: Option<TimeEntryId>,
    /// Total minutes of the day's roll-ups (the plain one and each project's).
    pub minutes: Minutes,
}

/// A still-open ticket from an earlier day that comes back in a tray (see
/// [`SqliteStore::tray_carried`]): a tray row, or a ticket on one of the user's entries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CarriedTicket {
    /// The ticket as a tray row. For a ticket on an entry, `id` is the entry ticket's id,
    /// `date` the entry's day, `minutes` 0 (its time is the entry's) and `note` its notepad.
    pub item: TrayItem,
    /// The entry it is on, with the entry's title, when it isn't a tray row.
    pub entry: Option<(TimeEntryId, String)>,
    /// The day it comes back, while it waits for it on the tray's day (round 21).
    pub snoozed_until: Option<Date>,
}

pub(crate) fn corrupt_date(text: &str) -> Result<Date> {
    parse_date(text).map_err(|_| StorageError::Corrupt("date"))
}

pub(crate) fn opt_uuid(text: Option<String>) -> Result<Option<Uuid>> {
    text.as_deref().map(parse_uuid).transpose()
}

macro_rules! project_columns {
    () => {
        "id, owner_id, name, description, requested_by, due_date, status, priority, \
         estimated_minutes, default_timesheet_code_id, color, archived, created_at, updated_at, \
         deleted_at"
    };
}

fn project_from_row(row: &SqliteRow) -> Result<Project> {
    let estimate: Option<i64> = row.try_get("estimated_minutes")?;
    let due: Option<String> = row.try_get("due_date")?;
    Ok(Project {
        id: ProjectId::from_uuid(parse_uuid(row.try_get("id")?)?),
        owner_id: OwnerId::from_uuid(parse_uuid(row.try_get("owner_id")?)?),
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        requested_by: row.try_get("requested_by")?,
        due_date: due.as_deref().map(corrupt_date).transpose()?,
        status: row.try_get("status")?,
        priority: row.try_get("priority")?,
        estimated_minutes: estimate
            .map(|m| u32_from(m, "estimate").map(Minutes))
            .transpose()?,
        default_timesheet_code_id: opt_uuid(row.try_get("default_timesheet_code_id")?)?
            .map(TimesheetCodeId::from_uuid),
        color: row.try_get("color")?,
        archived: row.try_get("archived")?,
        created_at: parse_ts(row.try_get("created_at")?)?,
        updated_at: parse_ts(row.try_get("updated_at")?)?,
        deleted_at: parse_opt_ts(row.try_get("deleted_at")?)?,
    })
}

macro_rules! entry_columns {
    () => {
        "id, owner_id, date, minutes, target_type, target_id, category, description, status, \
         priority, next_step, timesheet_code_id, legacy_ticket_text, source, created_at, \
         updated_at, deleted_at"
    };
}

fn parse_target_type(text: &str) -> Result<TargetType> {
    match text {
        "project" => Ok(TargetType::Project),
        "recurring" => Ok(TargetType::Recurring),
        "none" => Ok(TargetType::None),
        _ => Err(StorageError::Corrupt("target type")),
    }
}

pub(crate) fn entry_from_row(row: &SqliteRow) -> Result<(TimeEntry, bool)> {
    let target_type = parse_target_type(row.try_get("target_type")?)?;
    let target_id = opt_uuid(row.try_get("target_id")?)?;
    let source: Option<String> = row.try_get("source")?;
    let entry = TimeEntry {
        id: TimeEntryId::from_uuid(parse_uuid(row.try_get("id")?)?),
        owner_id: OwnerId::from_uuid(parse_uuid(row.try_get("owner_id")?)?),
        date: corrupt_date(row.try_get("date")?)?,
        minutes: Minutes(u32_from(row.try_get("minutes")?, "minutes")?),
        target: EntryTarget::from_columns(target_type, target_id)
            .ok_or(StorageError::Corrupt("target"))?,
        category: row.try_get("category")?,
        description: row.try_get("description")?,
        status: row.try_get("status")?,
        priority: row.try_get("priority")?,
        next_step: row.try_get("next_step")?,
        timesheet_code_id: opt_uuid(row.try_get("timesheet_code_id")?)?
            .map(TimesheetCodeId::from_uuid),
        legacy_ticket_text: row.try_get("legacy_ticket_text")?,
        created_at: parse_ts(row.try_get("created_at")?)?,
        updated_at: parse_ts(row.try_get("updated_at")?)?,
        deleted_at: parse_opt_ts(row.try_get("deleted_at")?)?,
    };
    Ok((entry, source.as_deref() == Some(SOURCE_TRAY)))
}

fn ticket_from_row(row: &SqliteRow) -> Result<Ticket> {
    Ok(Ticket {
        id: TicketId::from_uuid(parse_uuid(row.try_get("id")?)?),
        owner_id: OwnerId::from_uuid(parse_uuid(row.try_get("owner_id")?)?),
        time_entry_id: TimeEntryId::from_uuid(parse_uuid(row.try_get("time_entry_id")?)?),
        ticket_number: row.try_get("ticket_number")?,
        note: row.try_get("note")?,
        done: row.try_get("done")?,
        created_at: parse_ts(row.try_get("created_at")?)?,
        updated_at: parse_ts(row.try_get("updated_at")?)?,
        deleted_at: parse_opt_ts(row.try_get("deleted_at")?)?,
    })
}

macro_rules! tray_columns {
    () => {
        "id, owner_id, date, ticket_number, minutes, note, done, project_id, created_at, \
         updated_at, deleted_at, recurring_id"
    };
}

fn tray_from_row(row: &SqliteRow) -> Result<TrayItem> {
    Ok(TrayItem {
        id: TrayItemId::from_uuid(parse_uuid(row.try_get("id")?)?),
        owner_id: OwnerId::from_uuid(parse_uuid(row.try_get("owner_id")?)?),
        date: corrupt_date(row.try_get("date")?)?,
        ticket_number: row.try_get("ticket_number")?,
        minutes: Minutes(u32_from(row.try_get("minutes")?, "minutes")?),
        note: row.try_get("note")?,
        done: row.try_get("done")?,
        project_id: opt_uuid(row.try_get("project_id")?)?.map(ProjectId::from_uuid),
        recurring_id: opt_uuid(row.try_get("recurring_id")?)?.map(RecurringTaskId::from_uuid),
        created_at: parse_ts(row.try_get("created_at")?)?,
        updated_at: parse_ts(row.try_get("updated_at")?)?,
        deleted_at: parse_opt_ts(row.try_get("deleted_at")?)?,
    })
}

pub(crate) async fn project_exists(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: ProjectId,
) -> Result<()> {
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM projects WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL",
    )
    .bind(id.to_string())
    .bind(owner.to_string())
    .fetch_one(&mut *conn)
    .await?;
    if n == 0 {
        Err(StorageError::NotFound)
    } else {
        Ok(())
    }
}

async fn recurring_exists(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: RecurringTaskId,
) -> Result<()> {
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM recurring_tasks WHERE id = $1 AND owner_id = $2 \
         AND deleted_at IS NULL",
    )
    .bind(id.to_string())
    .bind(owner.to_string())
    .fetch_one(&mut *conn)
    .await?;
    if n == 0 {
        Err(StorageError::NotFound)
    } else {
        Ok(())
    }
}

pub(crate) async fn code_exists(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TimesheetCodeId,
) -> Result<()> {
    let n: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM timesheet_codes WHERE id = $1 AND owner_id = $2 \
         AND deleted_at IS NULL",
    )
    .bind(id.to_string())
    .bind(owner.to_string())
    .fetch_one(&mut *conn)
    .await?;
    if n == 0 {
        Err(StorageError::NotFound)
    } else {
        Ok(())
    }
}

async fn fetch_project(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: ProjectId,
) -> Result<Project> {
    let row = sqlx::query(concat!(
        "SELECT ",
        project_columns!(),
        " FROM projects WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL"
    ))
    .bind(id.to_string())
    .bind(owner.to_string())
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageError::NotFound)?;
    project_from_row(&row)
}

async fn ensure_unique_project(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    name: &str,
    except: Option<ProjectId>,
) -> Result<()> {
    let rows: Vec<(String, String)> =
        sqlx::query_as("SELECT id, name FROM projects WHERE owner_id = $1 AND deleted_at IS NULL")
            .bind(owner.to_string())
            .fetch_all(&mut *conn)
            .await?;
    let wanted = name.trim().to_lowercase();
    let except = except.map(|id| id.to_string());
    if rows
        .iter()
        .any(|(id, n)| Some(id) != except.as_ref() && n.trim().to_lowercase() == wanted)
    {
        return Err(StorageError::Duplicate(name.trim().to_string()));
    }
    Ok(())
}

/// Move tickets from one entry to another (a merge, or its undo).
async fn move_tickets(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    tickets: &[TicketId],
    from: TimeEntryId,
    to: TimeEntryId,
) -> Result<()> {
    let now = now_text();
    for ticket in tickets {
        sqlx::query(
            "UPDATE tickets SET time_entry_id = $1, updated_at = $2 WHERE id = $3 \
             AND owner_id = $4 AND time_entry_id = $5",
        )
        .bind(to.to_string())
        .bind(&now)
        .bind(ticket.to_string())
        .bind(owner.to_string())
        .bind(from.to_string())
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

async fn fetch_entry(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TimeEntryId,
) -> Result<(TimeEntry, bool)> {
    let row = sqlx::query(concat!(
        "SELECT ",
        entry_columns!(),
        " FROM time_entries WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL"
    ))
    .bind(id.to_string())
    .bind(owner.to_string())
    .fetch_optional(&mut *conn)
    .await?
    .ok_or(StorageError::NotFound)?;
    entry_from_row(&row)
}

async fn entry_tickets(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TimeEntryId,
) -> Result<Vec<Ticket>> {
    let rows = sqlx::query(
        "SELECT id, owner_id, time_entry_id, ticket_number, note, done, created_at, updated_at, \
         deleted_at FROM tickets WHERE owner_id = $1 AND time_entry_id = $2 \
         AND deleted_at IS NULL ORDER BY id",
    )
    .bind(owner.to_string())
    .bind(id.to_string())
    .fetch_all(&mut *conn)
    .await?;
    rows.iter().map(ticket_from_row).collect()
}

async fn entry_record(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TimeEntryId,
) -> Result<EntryRecord> {
    let (entry, is_tray) = fetch_entry(conn, owner, id).await?;
    let tickets = entry_tickets(conn, owner, id).await?;
    Ok(EntryRecord {
        entry,
        tickets,
        is_tray,
    })
}

/// Add tickets to an entry. Each joins its item (round 15): it starts still open
/// (`NEW_TICKET_DONE`), which reopens the item from the entry's day, and shows the item's
/// notepad. Back-dated work (before the ticket's newest day) takes the ticket as it stands
/// instead, so a closed ticket stays closed. A tray roll-up's tickets only mirror the tray
/// (their state lives there), so they have no item.
async fn insert_tickets(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    entry: TimeEntryId,
    tickets: &[String],
) -> Result<()> {
    let now = now_text();
    let (date, rollup): (String, Option<String>) =
        sqlx::query_as("SELECT date, source FROM time_entries WHERE id = $1 AND owner_id = $2")
            .bind(entry.to_string())
            .bind(owner.to_string())
            .fetch_optional(&mut *conn)
            .await?
            .ok_or(StorageError::NotFound)?;
    let date = corrupt_date(&date)?;
    for t in tickets {
        let item = match rollup {
            Some(_) => None,
            None => Some(item_for_number(conn, owner, t).await?),
        };
        let back = match &item {
            Some(i) => back_dated(date, newest_day(conn, owner, i.id).await?),
            None => false,
        };
        let done = match &item {
            None => true,
            Some(i) if back => i.done,
            Some(_) => NEW_TICKET_DONE,
        };
        sqlx::query(
            "INSERT INTO tickets (id, owner_id, time_entry_id, ticket_number, note, done, \
             item_id, created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8, NULL)",
        )
        .bind(TicketId::new().to_string())
        .bind(owner.to_string())
        .bind(entry.to_string())
        .bind(t)
        .bind(item.as_ref().and_then(|i| i.note.clone()))
        .bind(done)
        .bind(item.as_ref().map(|i| i.id.to_string()))
        .bind(&now)
        .execute(&mut *conn)
        .await?;
        if let Some(item) = item.filter(|_| !back) {
            set_item_done(conn, owner, item.id, NEW_TICKET_DONE, date).await?;
        }
    }
    Ok(())
}

fn clean_opt(value: &Option<String>) -> Option<String> {
    value
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn checked_entry(owner: OwnerId, input: &EntryInput) -> Result<TimeEntry> {
    let now = OffsetDateTime::now_utc();
    let entry = TimeEntry {
        id: TimeEntryId::new(),
        owner_id: owner,
        date: input.date,
        minutes: input.minutes,
        target: input.target(),
        category: clean_opt(&input.category),
        description: input.description.trim().to_string(),
        status: None,
        priority: None,
        next_step: input
            .next_step
            .as_deref()
            .map(str::trim_end)
            .filter(|v| !v.trim().is_empty())
            .map(str::to_string),
        timesheet_code_id: input.timesheet_code_id,
        legacy_ticket_text: None,
        created_at: now,
        updated_at: now,
        deleted_at: None,
    };
    validate_time_entry(&entry)?;
    Ok(entry)
}

async fn check_links(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    input: &EntryInput,
) -> Result<()> {
    match input.target() {
        EntryTarget::Project(p) => project_exists(conn, owner, p).await?,
        EntryTarget::Recurring(r) => recurring_exists(conn, owner, r).await?,
        EntryTarget::None => {}
    }
    if let Some(c) = input.timesheet_code_id {
        code_exists(conn, owner, c).await?;
    }
    Ok(())
}

/// Insert an entry. `source` marks a tray roll-up, and `tray_project` which project's
/// tray tickets it rolls up (`None` for the plain "Tickets" entry and for user entries).
pub(crate) async fn insert_entry(
    conn: &mut SqliteConnection,
    entry: &TimeEntry,
    source: Option<&str>,
    tray_project: Option<ProjectId>,
) -> Result<()> {
    sqlx::query(concat!(
        "INSERT INTO time_entries (",
        entry_columns!(),
        ", tray_project_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NULL, NULL, $9, $10, NULL, \
         $11, $12, $12, NULL, $13)"
    ))
    .bind(entry.id.to_string())
    .bind(entry.owner_id.to_string())
    .bind(format_date(entry.date))
    .bind(i64::from(entry.minutes.get()))
    .bind(entry.target.target_type().as_str())
    .bind(entry.target.target_id().map(|u| u.to_string()))
    .bind(entry.category.as_deref())
    .bind(&entry.description)
    .bind(entry.next_step.as_deref())
    .bind(entry.timesheet_code_id.map(|c| c.to_string()))
    .bind(source)
    .bind(format_timestamp(entry.created_at))
    .bind(tray_project.map(|p| p.to_string()))
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn set_minutes(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TimeEntryId,
    minutes: Minutes,
) -> Result<()> {
    if minutes.get() > MAX_ENTRY_MINUTES {
        return Err(CoreError::HoursTooLarge.into());
    }
    sqlx::query(
        "UPDATE time_entries SET minutes = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4 \
         AND minutes <> $1",
    )
    .bind(i64::from(minutes.get()))
    .bind(now_text())
    .bind(id.to_string())
    .bind(owner.to_string())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

async fn create_entry_in(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    input: &EntryInput,
    tickets: &str,
) -> Result<TimeEntryId> {
    let entry = checked_entry(owner, input)?;
    check_links(conn, owner, input).await?;
    let tickets = add_tickets::<&str>(&[], tickets)?;
    insert_entry(conn, &entry, None, None).await?;
    insert_tickets(conn, owner, entry.id, &tickets).await?;
    Ok(entry.id)
}

async fn tray_items(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
) -> Result<Vec<TrayItem>> {
    let rows = sqlx::query(concat!(
        "SELECT ",
        tray_columns!(),
        " FROM ticket_tray WHERE owner_id = $1 AND date = $2 AND deleted_at IS NULL ORDER BY id"
    ))
    .bind(owner.to_string())
    .bind(format_date(date))
    .fetch_all(&mut *conn)
    .await?;
    rows.iter().map(tray_from_row).collect()
}

/// Where a tray ticket's minutes go: a project's or a repeating thing's roll-up, or the
/// day's plain "Tickets" entry (`None`).
pub(crate) type TrayHome = Option<EntryTarget>;

fn tray_home(project: Option<ProjectId>, recurring: Option<RecurringTaskId>) -> TrayHome {
    match (project, recurring) {
        (Some(p), _) => Some(EntryTarget::Project(p)),
        (None, Some(r)) => Some(EntryTarget::Recurring(r)),
        (None, None) => None,
    }
}

/// The home a roll-up entry holds tickets for: its `tray_project_id`, else the repeating
/// thing it is logged against.
fn rollup_home(
    project: Option<String>,
    target_type: &str,
    target_id: Option<String>,
) -> Result<TrayHome> {
    let recurring = if target_type == "recurring" {
        opt_uuid(target_id)?.map(RecurringTaskId::from_uuid)
    } else {
        None
    };
    Ok(tray_home(
        opt_uuid(project)?.map(ProjectId::from_uuid),
        recurring,
    ))
}

/// The day's live roll-up entries, by the home they roll up (`None` = plain "Tickets").
async fn tray_entries(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
) -> Result<Vec<(TrayHome, TimeEntryId)>> {
    let rows: Vec<(String, Option<String>, String, Option<String>)> = sqlx::query_as(
        "SELECT id, tray_project_id, target_type, target_id FROM time_entries \
         WHERE owner_id = $1 AND date = $2 AND source = $3 AND deleted_at IS NULL ORDER BY id",
    )
    .bind(owner.to_string())
    .bind(format_date(date))
    .bind(SOURCE_TRAY)
    .fetch_all(&mut *conn)
    .await?;
    rows.into_iter()
        .map(|(id, project, kind, target)| {
            Ok((
                rollup_home(project, &kind, target)?,
                TimeEntryId::from_uuid(parse_uuid(&id)?),
            ))
        })
        .collect()
}

/// The day's plain "Tickets" roll-up entry, if there is one.
async fn tray_entry_id(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
) -> Result<Option<TimeEntryId>> {
    Ok(tray_entries(conn, owner, date)
        .await?
        .into_iter()
        .find(|(p, _)| p.is_none())
        .map(|(_, id)| id))
}

/// The home a roll-up entry rolls up: a project's, a repeating thing's, or `None` for the
/// plain one (and for an entry that isn't a roll-up).
async fn tray_group(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TimeEntryId,
) -> Result<TrayHome> {
    // tray_project_id, source, target_type, target_id
    type Row = (Option<String>, Option<String>, String, Option<String>);
    let row: Option<Row> = sqlx::query_as(
        "SELECT tray_project_id, source, target_type, target_id FROM time_entries \
         WHERE id = $1 AND owner_id = $2",
    )
    .bind(id.to_string())
    .bind(owner.to_string())
    .fetch_optional(&mut *conn)
    .await?;
    match row {
        Some((project, source, kind, target)) if source.as_deref() == Some(SOURCE_TRAY) => {
            rollup_home(project, &kind, target)
        }
        _ => Ok(None),
    }
}

/// The `COALESCE(project_id, '')` and `COALESCE(recurring_id, '')` values that pick a
/// home's tray rows.
fn home_keys(home: TrayHome) -> (String, String) {
    match home {
        Some(EntryTarget::Project(p)) => (p.to_string(), String::new()),
        Some(EntryTarget::Recurring(r)) => (String::new(), r.to_string()),
        _ => (String::new(), String::new()),
    }
}

/// Make the tickets on `entry` exactly `wanted` (ignoring case), keeping the
/// ones already there.
async fn replace_tickets(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    entry: TimeEntryId,
    wanted: &[String],
) -> Result<()> {
    let current = entry_tickets(conn, owner, entry).await?;
    let now = now_text();
    for t in &current {
        if !wanted
            .iter()
            .any(|w| w.eq_ignore_ascii_case(&t.ticket_number))
        {
            sqlx::query(
                "UPDATE tickets SET deleted_at = $1, updated_at = $1 WHERE id = $2 AND owner_id = $3",
            )
            .bind(&now)
            .bind(t.id.to_string())
            .bind(owner.to_string())
            .execute(&mut *conn)
            .await?;
        }
    }
    let missing: Vec<String> = wanted
        .iter()
        .filter(|w| {
            !current
                .iter()
                .any(|t| t.ticket_number.eq_ignore_ascii_case(w))
        })
        .cloned()
        .collect();
    insert_tickets(conn, owner, entry, &missing).await
}

/// The items of an entry's tickets, for [`refresh_items_of`].
const ENTRY_ITEMS: &str = "SELECT item_id FROM tickets WHERE owner_id = $1 AND time_entry_id = $2";
/// The items of a day's tray rows, for [`refresh_items_of`].
const TRAY_DAY_ITEMS: &str = "SELECT item_id FROM ticket_tray WHERE owner_id = $1 AND date = $2";

/// Bring the day's roll-up entries (one per project, plus the plain one) in line with
/// its tray.
pub(crate) async fn sync_tray(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
) -> Result<()> {
    let items = tray_items(conn, owner, date).await?;
    let triples: Vec<(String, Minutes, TrayHome)> = items
        .iter()
        .map(|i| {
            (
                i.ticket_number.clone(),
                i.minutes,
                tray_home(i.project_id, i.recurring_id),
            )
        })
        .collect();
    let existing = tray_entries(conn, owner, date).await?;
    for (group, action) in plan_rollups(&triples, &existing) {
        apply_rollup(conn, owner, date, group, action).await?;
    }
    Ok(())
}

async fn apply_rollup(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
    group: TrayHome,
    action: RollupAction,
) -> Result<()> {
    match action {
        RollupAction::Create(rollup) => {
            let now = OffsetDateTime::now_utc();
            let entry = TimeEntry {
                id: TimeEntryId::new(),
                owner_id: owner,
                date,
                minutes: rollup.minutes,
                target: group.unwrap_or(EntryTarget::None),
                category: None,
                description: TRAY_ENTRY_TITLE.to_string(),
                status: None,
                priority: None,
                next_step: None,
                timesheet_code_id: None,
                legacy_ticket_text: None,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };
            let tray_project = match group {
                Some(EntryTarget::Project(p)) => Some(p),
                _ => None,
            };
            insert_entry(conn, &entry, Some(SOURCE_TRAY), tray_project).await?;
            insert_tickets(conn, owner, entry.id, &rollup.tickets).await
        }
        RollupAction::Update { entry, rollup } => {
            set_minutes(conn, owner, entry, rollup.minutes).await?;
            replace_tickets(conn, owner, entry, &rollup.tickets).await
        }
        RollupAction::Remove(entry) => {
            sqlx::query(
                "UPDATE time_entries SET deleted_at = $1, updated_at = $1 \
                 WHERE id = $2 AND owner_id = $3",
            )
            .bind(now_text())
            .bind(entry.to_string())
            .bind(owner.to_string())
            .execute(&mut *conn)
            .await?;
            Ok(())
        }
        RollupAction::Nothing => Ok(()),
    }
}

async fn tray_day_in(conn: &mut SqliteConnection, owner: OwnerId, date: Date) -> Result<TrayDay> {
    let items = tray_items(conn, owner, date).await?;
    let entry_id = tray_entry_id(conn, owner, date).await?;
    let mut minutes = Minutes::ZERO;
    for (_, id) in tray_entries(conn, owner, date).await? {
        minutes = minutes + fetch_entry(conn, owner, id).await?.0.minutes;
    }
    Ok(TrayDay {
        date,
        items,
        entry_id,
        minutes,
    })
}

async fn live_tray_item(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TrayItemId,
) -> Result<TrayItem> {
    let row = sqlx::query(concat!(
        "SELECT ",
        tray_columns!(),
        " FROM ticket_tray WHERE owner_id = $1 AND id = $2 AND deleted_at IS NULL"
    ))
    .bind(owner.to_string())
    .bind(id.to_string())
    .fetch_optional(&mut *conn)
    .await?;
    tray_from_row(&row.ok_or(StorageError::NotFound)?)
}

/// Write a tray ticket's notepad: its item's, so it shows wherever the ticket does (round 15),
/// or the row's own when it has no item.
async fn set_tray_note_in(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TrayItemId,
    note: Option<&str>,
) -> Result<()> {
    match tray_row_item(&mut *conn, owner, &id.to_string()).await? {
        Some(of) => set_item_note(&mut *conn, owner, of, note).await,
        None => {
            sqlx::query(
                "UPDATE ticket_tray SET note = $1, updated_at = $2 WHERE id = $3 \
                 AND owner_id = $4",
            )
            .bind(note)
            .bind(now_text())
            .bind(id.to_string())
            .bind(owner.to_string())
            .execute(&mut *conn)
            .await?;
            Ok(())
        }
    }
}

async fn tray_item_date(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TrayItemId,
    live: bool,
) -> Result<Date> {
    let date: Option<String> = sqlx::query_scalar(
        "SELECT date FROM ticket_tray WHERE id = $1 AND owner_id = $2 \
         AND ((deleted_at IS NULL) = $3)",
    )
    .bind(id.to_string())
    .bind(owner.to_string())
    .bind(live)
    .fetch_optional(&mut *conn)
    .await?;
    corrupt_date(&date.ok_or(StorageError::NotFound)?)
}

/// Add one ticket to a day's tray as part of its item (round 15): the item's notepad and
/// project come along. It starts still open (`NEW_TICKET_DONE`), reopening the item from
/// `date`, unless the day is back-dated (before the ticket's newest day): then it takes the
/// ticket as it stands, so a closed ticket stays closed.
pub(crate) async fn insert_tray_row(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
    ticket: &str,
) -> Result<()> {
    let item = item_for_number(conn, owner, ticket).await?;
    let back = back_dated(date, newest_day(conn, owner, item.id).await?);
    let done = if back { item.done } else { NEW_TICKET_DONE };
    let now = now_text();
    sqlx::query(concat!(
        "INSERT INTO ticket_tray (",
        tray_columns!(),
        ", item_id) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9, NULL, $10, $11)"
    ))
    .bind(TrayItemId::new().to_string())
    .bind(owner.to_string())
    .bind(format_date(date))
    .bind(ticket)
    .bind(i64::from(DEFAULT_TRAY_MINUTES))
    .bind(item.note)
    .bind(done)
    .bind(item.project.map(|p| p.to_string()))
    .bind(&now)
    .bind(
        item.recurring
            .filter(|_| item.project.is_none())
            .map(|r| r.to_string()),
    )
    .bind(item.id.to_string())
    .execute(&mut *conn)
    .await?;
    if back {
        return Ok(());
    }
    set_item_done(conn, owner, item.id, done, date).await
}

async fn set_line_minutes(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TrayItemId,
    minutes: Minutes,
) -> Result<()> {
    sqlx::query(
        "UPDATE ticket_tray SET minutes = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
    )
    .bind(i64::from(minutes.get()))
    .bind(now_text())
    .bind(id.to_string())
    .bind(owner.to_string())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// The roll-up entry that counts a tray ticket (made by [`sync_tray`]).
async fn rollup_of(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
    id: TrayItemId,
) -> Result<TimeEntryId> {
    let home = tray_items(conn, owner, date)
        .await?
        .into_iter()
        .find(|i| i.id == id)
        .map(|i| tray_home(i.project_id, i.recurring_id))
        .ok_or(StorageError::NotFound)?;
    tray_entries(conn, owner, date)
        .await?
        .into_iter()
        .find(|(h, _)| *h == home)
        .map(|(_, entry)| entry)
        .ok_or(StorageError::NotFound)
}

/// Add minutes to a ticket's line on a day, making the line when it isn't there yet. A home
/// moves the line there; without one it stays where the ticket belongs.
async fn log_on_line(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    date: Date,
    ticket: &str,
    minutes: Minutes,
    home: EntryTarget,
) -> Result<LoggedLine> {
    let find = |items: Vec<TrayItem>| {
        items
            .into_iter()
            .find(|i| i.ticket_number.trim().eq_ignore_ascii_case(ticket))
    };
    let had = find(tray_items(conn, owner, date).await?);
    let line = match &had {
        Some(line) => line.clone(),
        None => {
            insert_tray_row(conn, owner, date, ticket).await?;
            find(tray_items(conn, owner, date).await?).ok_or(StorageError::NotFound)?
        }
    };
    let before = had.map(|l| l.minutes);
    let total = validate_tray_minutes(before.map_or(0, |m| m.0) + minutes.0)?;
    set_line_minutes(conn, owner, line.id, total).await?;
    if home != EntryTarget::None && Some(home) != tray_home(line.project_id, line.recurring_id) {
        tray_set_home(conn, owner, line.id, Some(home)).await?;
    }
    Ok(LoggedLine {
        id: line.id,
        ticket: line.ticket_number,
        before,
        minutes: total,
    })
}

/// Move a tray ticket to a home; its item remembers it for the ticket's next days (days
/// already logged keep theirs).
async fn tray_set_home(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: TrayItemId,
    home: TrayHome,
) -> Result<TrayDay> {
    let date = tray_item_date(conn, owner, id, true).await?;
    let (project, recurring) = match home {
        Some(EntryTarget::Project(p)) => (Some(p.to_string()), None),
        Some(EntryTarget::Recurring(r)) => (None, Some(r.to_string())),
        _ => (None, None),
    };
    sqlx::query(
        "UPDATE ticket_tray SET project_id = $1, recurring_id = $2, updated_at = $3 \
         WHERE id = $4 AND owner_id = $5",
    )
    .bind(project)
    .bind(recurring)
    .bind(now_text())
    .bind(id.to_string())
    .bind(owner.to_string())
    .execute(&mut *conn)
    .await?;
    if let Some(of) = tray_row_item(conn, owner, &id.to_string()).await? {
        set_item_home(conn, owner, of, home).await?;
    }
    sync_tray(conn, owner, date).await?;
    tray_day_in(conn, owner, date).await
}

impl SqliteStore {
    // ---------- projects ----------

    /// Live projects, active first, then by name.
    pub async fn list_projects(&self, owner: OwnerId) -> Result<Vec<Project>> {
        let rows = sqlx::query(concat!(
            "SELECT ",
            project_columns!(),
            " FROM projects WHERE owner_id = $1 AND deleted_at IS NULL \
             ORDER BY archived, lower(name), id"
        ))
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(project_from_row).collect()
    }

    /// Add a project. Without a colour it gets the next unused palette colour.
    pub async fn create_project(
        &self,
        owner: OwnerId,
        name: &str,
        color: Option<&str>,
    ) -> Result<Project> {
        let color = color.map(validate_color).transpose()?;
        let mut tx = self.write_tx().await?;
        ensure_unique_project(&mut tx, owner, name, None).await?;
        let used: Vec<Option<String>> = sqlx::query_scalar(
            "SELECT color FROM projects WHERE owner_id = $1 AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .fetch_all(&mut *tx)
        .await?;
        let now = parse_ts(&now_text())?;
        let project = Project {
            id: ProjectId::new(),
            owner_id: owner,
            name: name.trim().to_string(),
            description: String::new(),
            requested_by: None,
            due_date: None,
            status: None,
            priority: None,
            estimated_minutes: None,
            default_timesheet_code_id: None,
            color: Some(color.unwrap_or_else(|| next_project_color(&used))),
            archived: false,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        validate_project(&project)?;
        sqlx::query(concat!(
            "INSERT INTO projects (",
            project_columns!(),
            ") VALUES ($1, $2, $3, '', NULL, NULL, NULL, NULL, NULL, NULL, $4, FALSE, $5, $5, NULL)"
        ))
        .bind(project.id.to_string())
        .bind(owner.to_string())
        .bind(&project.name)
        .bind(project.color.as_deref())
        .bind(format_timestamp(now))
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(project)
    }

    /// Change a project's name, colour, default code or archived flag.
    pub async fn update_project(
        &self,
        owner: OwnerId,
        id: ProjectId,
        input: &ProjectInput,
    ) -> Result<Project> {
        let color = input.color.as_deref().map(validate_color).transpose()?;
        let mut tx = self.write_tx().await?;
        let mut project = fetch_project(&mut tx, owner, id).await?;
        project.name = input.name.trim().to_string();
        validate_project(&project)?;
        ensure_unique_project(&mut tx, owner, &project.name, Some(id)).await?;
        if let Some(code) = input.default_timesheet_code_id {
            code_exists(&mut tx, owner, code).await?;
        }
        sqlx::query(
            "UPDATE projects SET name = $1, color = $2, default_timesheet_code_id = $3, \
             archived = $4, updated_at = $5 WHERE id = $6 AND owner_id = $7",
        )
        .bind(&project.name)
        .bind(color)
        .bind(input.default_timesheet_code_id.map(|c| c.to_string()))
        .bind(input.archived)
        .bind(now_text())
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        let updated = fetch_project(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(updated)
    }

    // ---------- entries ----------

    /// One live entry with its tickets.
    pub async fn get_entry(&self, owner: OwnerId, id: TimeEntryId) -> Result<EntryRecord> {
        let mut conn = self.pool.acquire().await?;
        entry_record(&mut conn, owner, id).await
    }

    /// The day of the earliest live entry, if there is one (so nothing before it counts as
    /// a missed day).
    pub async fn first_entry_date(&self, owner: OwnerId) -> Result<Option<Date>> {
        let mut conn = self.pool.acquire().await?;
        let first: Option<String> = sqlx::query_scalar(
            "SELECT MIN(date) FROM time_entries WHERE owner_id = $1 AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .fetch_one(&mut *conn)
        .await?;
        first.as_deref().map(corrupt_date).transpose()
    }

    /// Live entries from `from` to `to` (inclusive), by date then creation.
    pub async fn list_entries(
        &self,
        owner: OwnerId,
        from: Date,
        to: Date,
    ) -> Result<Vec<EntryRecord>> {
        let mut conn = self.pool.acquire().await?;
        let rows = sqlx::query(concat!(
            "SELECT ",
            entry_columns!(),
            " FROM time_entries WHERE owner_id = $1 AND date >= $2 AND date <= $3 \
             AND deleted_at IS NULL ORDER BY date, id"
        ))
        .bind(owner.to_string())
        .bind(format_date(from))
        .bind(format_date(to))
        .fetch_all(&mut *conn)
        .await?;
        let mut records: Vec<EntryRecord> = rows
            .iter()
            .map(|r| {
                entry_from_row(r).map(|(entry, is_tray)| EntryRecord {
                    entry,
                    tickets: Vec::new(),
                    is_tray,
                })
            })
            .collect::<Result<_>>()?;
        let ticket_rows = sqlx::query(
            "SELECT t.id, t.owner_id, t.time_entry_id, t.ticket_number, t.note, t.done, \
             t.created_at, t.updated_at, t.deleted_at FROM tickets t \
             JOIN time_entries e ON e.id = t.time_entry_id \
             WHERE t.owner_id = $1 AND e.owner_id = $1 AND e.date >= $2 AND e.date <= $3 \
             AND e.deleted_at IS NULL AND t.deleted_at IS NULL ORDER BY t.id",
        )
        .bind(owner.to_string())
        .bind(format_date(from))
        .bind(format_date(to))
        .fetch_all(&mut *conn)
        .await?;
        let at: std::collections::HashMap<TimeEntryId, usize> = records
            .iter()
            .enumerate()
            .map(|(i, r)| (r.entry.id, i))
            .collect();
        for row in &ticket_rows {
            let ticket = ticket_from_row(row)?;
            if let Some(&i) = at.get(&ticket.time_entry_id) {
                records[i].tickets.push(ticket);
            }
        }
        Ok(records)
    }

    /// Add an entry with tickets pasted as text (split like multi-paste).
    pub async fn create_entry(
        &self,
        owner: OwnerId,
        input: &EntryInput,
        tickets: &str,
    ) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let id = create_entry_in(&mut tx, owner, input, tickets).await?;
        let rec = entry_record(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Split an entry in two (round 21): the first keeps its tickets and notepad and takes
    /// `first_minutes` and `first_description`; a new entry on the same day takes the rest of
    /// the time, with `second`'s name and home. Returns both.
    pub async fn split_entry(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        first_minutes: Minutes,
        first_description: &str,
        second: &SplitSecond,
    ) -> Result<(EntryRecord, EntryRecord)> {
        let mut tx = self.write_tx().await?;
        let (current, is_tray) = fetch_entry(&mut tx, owner, id).await?;
        if is_tray {
            return Err(CoreError::ReshapeTray.into());
        }
        let (first, rest) = check_split(current.minutes, first_minutes)?;
        let (project, recurring) = match current.target {
            EntryTarget::Project(p) => (Some(p), None),
            EntryTarget::Recurring(r) => (None, Some(r)),
            EntryTarget::None => (None, None),
        };
        let first_input = EntryInput {
            date: current.date,
            minutes: first,
            description: first_description.to_string(),
            project,
            recurring,
            category: current.category.clone(),
            next_step: current.next_step.clone(),
            timesheet_code_id: current.timesheet_code_id,
        };
        let checked = checked_entry(owner, &first_input)?;
        sqlx::query(
            "UPDATE time_entries SET minutes = $1, description = $2, updated_at = $3 \
             WHERE id = $4 AND owner_id = $5",
        )
        .bind(i64::from(checked.minutes.get()))
        .bind(&checked.description)
        .bind(now_text())
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        let (project, recurring) = match second.home {
            SplitHome::Same => (project, recurring),
            SplitHome::Project(p) => (p, None),
        };
        let second_input = EntryInput {
            date: current.date,
            minutes: rest,
            description: second.description.clone(),
            project,
            recurring,
            category: current.category.clone(),
            next_step: None,
            timesheet_code_id: current.timesheet_code_id,
        };
        let made = create_entry_in(&mut tx, owner, &second_input, "").await?;
        let a = entry_record(&mut tx, owner, id).await?;
        let b = entry_record(&mut tx, owner, made).await?;
        tx.commit().await?;
        Ok((a, b))
    }

    /// Merge `other` into `keep` (round 21): `keep` gets both times, both notepads and the
    /// tickets it didn't have; `other` is removed. Same day only, never a tray roll-up
    /// (`shiftbook_core::reshape::merge`). What it returns is enough to undo it.
    pub async fn merge_entries(
        &self,
        owner: OwnerId,
        keep: TimeEntryId,
        other: TimeEntryId,
    ) -> Result<MergeDone> {
        if keep == other {
            return Err(CoreError::MergeSame.into());
        }
        let mut tx = self.write_tx().await?;
        let a = entry_record(&mut tx, owner, keep).await?;
        let b = entry_record(&mut tx, owner, other).await?;
        let numbers = |r: &EntryRecord| -> Vec<String> {
            r.tickets.iter().map(|t| t.ticket_number.clone()).collect()
        };
        let (an, bn) = (numbers(&a), numbers(&b));
        let (at, bt): (Vec<&str>, Vec<&str>) = (
            an.iter().map(String::as_str).collect(),
            bn.iter().map(String::as_str).collect(),
        );
        let merged = merge(
            &MergePart {
                date: a.entry.date,
                minutes: a.entry.minutes,
                notes: a.entry.next_step.as_deref(),
                tickets: &at,
                is_tray: a.is_tray,
            },
            &MergePart {
                date: b.entry.date,
                minutes: b.entry.minutes,
                notes: b.entry.next_step.as_deref(),
                tickets: &bt,
                is_tray: b.is_tray,
            },
        )?;
        let now = now_text();
        sqlx::query(
            "UPDATE time_entries SET minutes = $1, next_step = $2, updated_at = $3 \
             WHERE id = $4 AND owner_id = $5",
        )
        .bind(i64::from(merged.minutes.get()))
        .bind(merged.notes.as_deref())
        .bind(&now)
        .bind(keep.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        let moved: Vec<TicketId> = merged.moved.iter().map(|&i| b.tickets[i].id).collect();
        move_tickets(&mut tx, owner, &moved, other, keep).await?;
        sqlx::query(
            "UPDATE time_entries SET deleted_at = $1, updated_at = $1 WHERE id = $2 AND owner_id = $3",
        )
        .bind(&now)
        .bind(other.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        refresh_items_of(&mut tx, owner, ENTRY_ITEMS, &other.to_string()).await?;
        refresh_items_of(&mut tx, owner, ENTRY_ITEMS, &keep.to_string()).await?;
        let entry = entry_record(&mut tx, owner, keep).await?;
        tx.commit().await?;
        Ok(MergeDone {
            entry,
            moved,
            minutes_before: a.entry.minutes,
            notes_before: a.entry.next_step,
        })
    }

    /// Undo [`Self::merge_entries`]: `other` comes back with the tickets that moved, and
    /// `keep` gets the time and notepad it had. `merged` is the notepad right after the merge:
    /// when something was written in it since, the notepad stays as it is.
    #[allow(clippy::too_many_arguments)]
    pub async fn unmerge_entries(
        &self,
        owner: OwnerId,
        keep: TimeEntryId,
        other: TimeEntryId,
        minutes: Minutes,
        notes: Option<&str>,
        merged: Option<&str>,
        moved: &[TicketId],
    ) -> Result<EntryRecord> {
        if minutes.get() > MAX_ENTRY_MINUTES {
            return Err(CoreError::HoursTooLarge.into());
        }
        let mut tx = self.write_tx().await?;
        let (kept, _) = fetch_entry(&mut tx, owner, keep).await?;
        let written = kept.next_step.as_deref().map(str::trim);
        let notes = if written == merged.map(str::trim).filter(|n| !n.is_empty()) {
            notes
        } else {
            written
        };
        let now = now_text();
        let back = sqlx::query(
            "UPDATE time_entries SET deleted_at = NULL, updated_at = $1 WHERE id = $2 \
             AND owner_id = $3 AND deleted_at IS NOT NULL AND source IS NULL",
        )
        .bind(&now)
        .bind(other.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        if back.rows_affected() == 0 {
            return Err(StorageError::NotFound);
        }
        move_tickets(&mut tx, owner, moved, keep, other).await?;
        sqlx::query(
            "UPDATE time_entries SET minutes = $1, next_step = $2, updated_at = $3 \
             WHERE id = $4 AND owner_id = $5",
        )
        .bind(i64::from(minutes.get()))
        .bind(notes.map(str::trim).filter(|n| !n.is_empty()))
        .bind(&now)
        .bind(keep.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        refresh_items_of(&mut tx, owner, ENTRY_ITEMS, &other.to_string()).await?;
        refresh_items_of(&mut tx, owner, ENTRY_ITEMS, &keep.to_string()).await?;
        let entry = entry_record(&mut tx, owner, keep).await?;
        tx.commit().await?;
        Ok(entry)
    }

    /// Change an entry. A tray roll-up entry keeps its date and minutes (they
    /// come from the tray).
    pub async fn update_entry(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        input: &EntryInput,
    ) -> Result<EntryRecord> {
        self.edit_entry(owner, id, |_| input.clone()).await
    }

    /// Change only some parts of an entry; the rest stay as they are now, the notepad always.
    pub async fn change_entry(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        changes: &EntryChanges,
    ) -> Result<EntryRecord> {
        self.edit_entry(owner, id, |now| changes.onto(now)).await
    }

    async fn edit_entry(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        edit: impl FnOnce(&TimeEntry) -> EntryInput + Send,
    ) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let (current, is_tray) = fetch_entry(&mut tx, owner, id).await?;
        let mut input = edit(&current);
        if is_tray {
            input.minutes = current.minutes;
            input.date = current.date;
            // A roll-up keeps the home it rolls up; the plain one can't go under a
            // repeating thing (its tickets would sit in the wrong place).
            match tray_group(&mut tx, owner, id).await? {
                Some(EntryTarget::Project(p)) => {
                    input.project = Some(p);
                    input.recurring = None;
                }
                Some(EntryTarget::Recurring(r)) => {
                    input.project = None;
                    input.recurring = Some(r);
                }
                _ => input.recurring = None,
            }
        }
        let checked = checked_entry(owner, &input)?;
        check_links(&mut tx, owner, &input).await?;
        sqlx::query(
            "UPDATE time_entries SET date = $1, minutes = $2, target_type = $3, target_id = $4, \
             category = $5, description = $6, next_step = $7, timesheet_code_id = $8, \
             updated_at = $9 WHERE id = $10 AND owner_id = $11",
        )
        .bind(format_date(checked.date))
        .bind(i64::from(checked.minutes.get()))
        .bind(checked.target.target_type().as_str())
        .bind(checked.target.target_id().map(|u| u.to_string()))
        .bind(checked.category.as_deref())
        .bind(&checked.description)
        .bind(checked.next_step.as_deref())
        .bind(checked.timesheet_code_id.map(|c| c.to_string()))
        .bind(now_text())
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        let rec = entry_record(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Log a jot (any note) as an entry on `date` (round 14, see
    /// `shiftbook_core::notes::jot_to_entry`): its title says what was done, the rest becomes
    /// the entry's notes, ticket numbers in it become tickets, and it keeps the note's project.
    /// The note moves to the archive in the same step, and the entry takes its spot on the Desk.
    pub async fn log_note(
        &self,
        owner: OwnerId,
        id: NoteId,
        date: Date,
        minutes: u32,
    ) -> Result<EntryRecord> {
        let note = self.get_note(owner, id).await?;
        let made = jot_to_entry(&note.title, &note.body);
        let input = EntryInput {
            date,
            minutes: Minutes(minutes),
            description: made.description,
            project: note.project_id,
            recurring: None,
            category: None,
            next_step: made.notes,
            timesheet_code_id: None,
        };
        let now = now_text();
        let mut tx = self.write_tx().await?;
        let entry = create_entry_in(&mut tx, owner, &input, &made.tickets.join("\n")).await?;
        sqlx::query(
            "UPDATE notes SET archived_at = $1, updated_at = $1 \
             WHERE id = $2 AND owner_id = $3 AND deleted_at IS NULL",
        )
        .bind(&now)
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        // The entry's card takes the jot's spot on the Desk (and Undo brings the jot back
        // there, since its own spot is kept).
        crate::canvas::copy_spot(
            &mut tx,
            owner,
            (CardKind::Note, *id.as_uuid()),
            (CardKind::Entry, *entry.as_uuid()),
        )
        .await?;
        let rec = entry_record(&mut tx, owner, entry).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Add `minutes` of work on an entry, landing on `day` (see
    /// `shiftbook_core::quicklog::plan_add_time`): the entry itself when it's from `day`, else
    /// `day`'s entry with the same title and project, else a copy of it on `day`. Returns the
    /// entry that got the time and whether it was made just now.
    pub async fn add_time_on(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        day: Date,
        minutes: u32,
    ) -> Result<(EntryRecord, bool)> {
        let rec = self.get_entry(owner, id).await?;
        if rec.is_tray {
            return Err(StorageError::TrayManaged);
        }
        let on_day = self.list_entries(owner, day, day).await?;
        let listed: Vec<(TimeEntryId, &str, EntryTarget, bool)> = on_day
            .iter()
            .map(|r| {
                (
                    r.entry.id,
                    r.entry.description.as_str(),
                    r.entry.target,
                    r.is_tray,
                )
            })
            .collect();
        let e = &rec.entry;
        let plan = plan_add_time((e.id, e.date, &e.description, e.target), day, &listed);
        let delta = i32::try_from(minutes).map_err(|_| CoreError::HoursTooLarge)?;
        match plan {
            AddTimePlan::AddTo(to) => Ok((self.add_entry_minutes(owner, to, delta).await?, false)),
            AddTimePlan::Copy => {
                let input = EntryInput {
                    date: day,
                    minutes: Minutes(minutes),
                    description: e.description.clone(),
                    project: match e.target {
                        EntryTarget::Project(p) => Some(p),
                        _ => None,
                    },
                    recurring: match e.target {
                        EntryTarget::Recurring(r) => Some(r),
                        _ => None,
                    },
                    category: e.category.clone(),
                    next_step: None,
                    timesheet_code_id: e.timesheet_code_id,
                };
                let tickets: Vec<&str> = rec
                    .tickets
                    .iter()
                    .map(|t| t.ticket_number.as_str())
                    .collect();
                Ok((
                    self.create_entry(owner, &input, &tickets.join("\n"))
                        .await?,
                    true,
                ))
            }
        }
    }

    /// Add (or with a negative number, take away) minutes. Never below zero;
    /// over 24 hours is refused. Not allowed on the tray roll-up.
    pub async fn add_entry_minutes(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        delta: i32,
    ) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let (entry, is_tray) = fetch_entry(&mut tx, owner, id).await?;
        if is_tray {
            return Err(StorageError::TrayManaged);
        }
        let next = (i64::from(entry.minutes.get()) + i64::from(delta)).max(0);
        let next = u32::try_from(next).map_err(|_| CoreError::HoursTooLarge)?;
        set_minutes(&mut tx, owner, id, Minutes(next)).await?;
        let rec = entry_record(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Save an entry's notepad (its notes; blank clears them). Works on tray roll-ups too.
    /// With `was`, the text the screen started from, newer text is never written over.
    pub async fn set_entry_notes(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        notes: &str,
        was: Option<&str>,
    ) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let (now, _) = fetch_entry(&mut tx, owner, id).await?;
        not_newer(was, now.next_step.as_deref(), notes)?;
        let notes = clean_notes(notes)?;
        sqlx::query(
            "UPDATE time_entries SET next_step = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
        )
        .bind(notes)
        .bind(now_text())
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        let rec = entry_record(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Choose the timesheet code for several entries at once (`None` goes back to the usual
    /// code). Works on tray roll-ups too. All or nothing.
    pub async fn set_entry_codes(
        &self,
        owner: OwnerId,
        ids: &[TimeEntryId],
        code: Option<TimesheetCodeId>,
    ) -> Result<()> {
        let mut tx = self.write_tx().await?;
        if let Some(c) = code {
            code_exists(&mut tx, owner, c).await?;
        }
        let now = now_text();
        for id in ids {
            fetch_entry(&mut tx, owner, *id).await?;
            sqlx::query(
                "UPDATE time_entries SET timesheet_code_id = $1, updated_at = $2 \
                 WHERE id = $3 AND owner_id = $4",
            )
            .bind(code.map(|c| c.to_string()))
            .bind(&now)
            .bind(id.to_string())
            .bind(owner.to_string())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Soft-delete an entry. Deleting a tray roll-up also takes its tickets out of that
    /// day's tray: all of the plain entry's, or one project's (restoring brings both back).
    pub async fn delete_entry(&self, owner: OwnerId, id: TimeEntryId) -> Result<()> {
        let mut tx = self.write_tx().await?;
        let (entry, is_tray) = fetch_entry(&mut tx, owner, id).await?;
        let now = now_text();
        sqlx::query(
            "UPDATE time_entries SET deleted_at = $1, updated_at = $1 WHERE id = $2 AND owner_id = $3",
        )
        .bind(&now)
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        if is_tray {
            let group = tray_group(&mut tx, owner, id).await?;
            sqlx::query(
                "UPDATE ticket_tray SET deleted_at = $1, updated_at = $1 \
                 WHERE owner_id = $2 AND date = $3 AND deleted_at IS NULL \
                 AND COALESCE(project_id, '') = $4 AND COALESCE(recurring_id, '') = $5",
            )
            .bind(&now)
            .bind(owner.to_string())
            .bind(format_date(entry.date))
            .bind(home_keys(group).0)
            .bind(home_keys(group).1)
            .execute(&mut *tx)
            .await?;
            refresh_items_of(&mut tx, owner, TRAY_DAY_ITEMS, &format_date(entry.date)).await?;
        } else {
            refresh_items_of(&mut tx, owner, ENTRY_ITEMS, &id.to_string()).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Undo a delete.
    pub async fn restore_entry(&self, owner: OwnerId, id: TimeEntryId) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let row: Option<(String, Option<String>, String)> = sqlx::query_as(
            "SELECT date, source, deleted_at FROM time_entries \
             WHERE id = $1 AND owner_id = $2 AND deleted_at IS NOT NULL",
        )
        .bind(id.to_string())
        .bind(owner.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let (date, source, deleted_at) = row.ok_or(StorageError::NotFound)?;
        let is_tray = source.as_deref() == Some(SOURCE_TRAY);
        let group = tray_group(&mut tx, owner, id).await?;
        if is_tray
            && tray_entries(&mut tx, owner, corrupt_date(&date)?)
                .await?
                .iter()
                .any(|(g, _)| *g == group)
        {
            return Err(StorageError::Duplicate(TRAY_ENTRY_TITLE.to_string()));
        }
        let now = now_text();
        sqlx::query(
            "UPDATE time_entries SET deleted_at = NULL, updated_at = $1 WHERE id = $2 AND owner_id = $3",
        )
        .bind(&now)
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        if is_tray {
            sqlx::query(
                "UPDATE ticket_tray SET deleted_at = NULL, updated_at = $1 \
                 WHERE owner_id = $2 AND date = $3 AND deleted_at = $4 \
                 AND COALESCE(project_id, '') = $5 AND COALESCE(recurring_id, '') = $6",
            )
            .bind(&now)
            .bind(owner.to_string())
            .bind(&date)
            .bind(&deleted_at)
            .bind(home_keys(group).0)
            .bind(home_keys(group).1)
            .execute(&mut *tx)
            .await?;
            sync_tray(&mut tx, owner, corrupt_date(&date)?).await?;
            refresh_items_of(&mut tx, owner, TRAY_DAY_ITEMS, &date).await?;
        } else {
            refresh_items_of(&mut tx, owner, ENTRY_ITEMS, &id.to_string()).await?;
        }
        let rec = entry_record(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Paste tickets onto an entry (multi-paste; repeats skipped).
    pub async fn add_entry_tickets(
        &self,
        owner: OwnerId,
        id: TimeEntryId,
        text: &str,
    ) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let (_, is_tray) = fetch_entry(&mut tx, owner, id).await?;
        if is_tray {
            return Err(StorageError::TrayManaged);
        }
        let existing: Vec<String> = entry_tickets(&mut tx, owner, id)
            .await?
            .into_iter()
            .map(|t| t.ticket_number)
            .collect();
        let added = add_tickets(&existing, text)?;
        insert_tickets(&mut tx, owner, id, &added).await?;
        let rec = entry_record(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Tick an entry's ticket done, or mark it still open (round 14). Returns the entry.
    pub async fn set_ticket_done(
        &self,
        owner: OwnerId,
        ticket: TicketId,
        done: bool,
    ) -> Result<EntryRecord> {
        self.change_ticket(owner, ticket, Some(done), None, None)
            .await
    }

    /// Write an entry ticket's notepad (blank clears it). Returns the entry. `was` as in
    /// [`Self::set_entry_notes`].
    pub async fn set_ticket_note(
        &self,
        owner: OwnerId,
        ticket: TicketId,
        note: &str,
        was: Option<&str>,
    ) -> Result<EntryRecord> {
        self.change_ticket(owner, ticket, None, Some(note), was)
            .await
    }

    async fn change_ticket(
        &self,
        owner: OwnerId,
        ticket: TicketId,
        done: Option<bool>,
        note: Option<&str>,
        was: Option<&str>,
    ) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let entry: Option<String> = sqlx::query_scalar(
            "SELECT time_entry_id FROM tickets WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL",
        )
        .bind(ticket.to_string())
        .bind(owner.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let entry = TimeEntryId::from_uuid(parse_uuid(&entry.ok_or(StorageError::NotFound)?)?);
        let (current, is_tray) = fetch_entry(&mut tx, owner, entry).await?;
        if is_tray {
            return Err(StorageError::TrayManaged);
        }
        let note = match note {
            Some(new) => {
                let rec = entry_record(&mut tx, owner, entry).await?;
                let stored = rec.tickets.iter().find(|t| t.id == ticket);
                not_newer(was, stored.and_then(|t| t.note.as_deref()), new)?;
                Some(clean_notes(new)?)
            }
            None => None,
        };
        // The ticket's item changes (round 15), so it changes everywhere the ticket appears.
        if let Some(of) = ticket_item(&mut tx, owner, &ticket.to_string()).await? {
            if let Some(done) = done {
                set_item_done(&mut tx, owner, of, done, current.date).await?;
            }
            if let Some(note) = note {
                set_item_note(&mut tx, owner, of, note.as_deref()).await?;
            }
            let rec = entry_record(&mut tx, owner, entry).await?;
            tx.commit().await?;
            return Ok(rec);
        }
        let now = now_text();
        if let Some(done) = done {
            sqlx::query(
                "UPDATE tickets SET done = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
            )
            .bind(done)
            .bind(&now)
            .bind(ticket.to_string())
            .bind(owner.to_string())
            .execute(&mut *tx)
            .await?;
        }
        if let Some(note) = note {
            sqlx::query(
                "UPDATE tickets SET note = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
            )
            .bind(note)
            .bind(&now)
            .bind(ticket.to_string())
            .bind(owner.to_string())
            .execute(&mut *tx)
            .await?;
        }
        let rec = entry_record(&mut tx, owner, entry).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// Numbers of the tickets on entries (not the tray's) still open, oldest first.
    pub async fn open_entry_tickets(&self, owner: OwnerId) -> Result<Vec<String>> {
        Ok(sqlx::query_scalar(
            "SELECT t.ticket_number FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
             WHERE t.owner_id = $1 AND e.owner_id = $1 AND t.done = FALSE \
             AND t.deleted_at IS NULL AND e.deleted_at IS NULL AND e.source IS NULL \
             ORDER BY e.date, t.created_at",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?)
    }

    /// Remove one ticket from its entry (soft delete). Returns the entry.
    pub async fn remove_ticket(&self, owner: OwnerId, ticket: TicketId) -> Result<EntryRecord> {
        let mut tx = self.write_tx().await?;
        let entry: Option<String> = sqlx::query_scalar(
            "SELECT time_entry_id FROM tickets WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL",
        )
        .bind(ticket.to_string())
        .bind(owner.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let entry = TimeEntryId::from_uuid(parse_uuid(&entry.ok_or(StorageError::NotFound)?)?);
        let (_, is_tray) = fetch_entry(&mut tx, owner, entry).await?;
        if is_tray {
            return Err(StorageError::TrayManaged);
        }
        sqlx::query(
            "UPDATE tickets SET deleted_at = $1, updated_at = $1 WHERE id = $2 AND owner_id = $3",
        )
        .bind(now_text())
        .bind(ticket.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        if let Some(of) = ticket_item(&mut tx, owner, &ticket.to_string()).await? {
            refresh_item(&mut tx, owner, of).await?;
        }
        let rec = entry_record(&mut tx, owner, entry).await?;
        tx.commit().await?;
        Ok(rec)
    }

    /// The most recent earlier user entry carrying one of `tickets` (tray roll-ups excluded).
    async fn past_use(
        conn: &mut SqliteConnection,
        owner: OwnerId,
        tickets: &[String],
    ) -> Result<Option<PastUse>> {
        let mut best: Option<(String, String, PastUse)> = None;
        for t in tickets {
            let row = sqlx::query(
                "SELECT e.date, e.id, e.description, e.target_type, e.target_id \
                 FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
                 WHERE t.owner_id = $1 AND e.owner_id = $1 AND lower(t.ticket_number) = lower($2) \
                 AND t.deleted_at IS NULL AND e.deleted_at IS NULL AND e.source IS NULL \
                 ORDER BY e.date DESC, e.id DESC LIMIT 1",
            )
            .bind(owner.to_string())
            .bind(t)
            .fetch_optional(&mut *conn)
            .await?;
            if let Some(row) = row {
                let date: String = row.try_get("date")?;
                let id: String = row.try_get("id")?;
                let target = EntryTarget::from_columns(
                    parse_target_type(row.try_get("target_type")?)?,
                    opt_uuid(row.try_get("target_id")?)?,
                )
                .ok_or(StorageError::Corrupt("target"))?;
                let found = PastUse {
                    description: row.try_get("description")?,
                    target,
                };
                let newer = best.as_ref().is_none_or(|(d, i, _)| (&date, &id) > (d, i));
                if newer {
                    best = Some((date, id, found));
                }
            }
        }
        Ok(best.map(|(_, _, p)| p))
    }

    /// Earlier work (within [`SAME_WORK_DAYS`] up to `day`) whose title is `words`: what
    /// Log work's "Add to …?" is about.
    pub async fn same_work(
        &self,
        owner: OwnerId,
        day: Date,
        words: &str,
    ) -> Result<Option<SameWork>> {
        if words.trim().is_empty() {
            return Ok(None);
        }
        let records = self
            .list_entries(owner, add_days(day, -SAME_WORK_DAYS), day)
            .await?;
        let tickets: Vec<Vec<(String, bool)>> = records
            .iter()
            .map(|r| {
                r.tickets
                    .iter()
                    .map(|t| (t.ticket_number.clone(), t.done))
                    .collect()
            })
            .collect();
        let lines: Vec<WorkLine<'_>> = records
            .iter()
            .zip(&tickets)
            .map(|(r, t)| WorkLine {
                entry: &r.entry,
                tickets: t,
                rollup: r.is_tray,
            })
            .collect();
        Ok(same_work(words, day, &lines))
    }

    /// Log work: add `minutes` on `date` following `shiftbook_core::quicklog`.
    /// The capture's own hours and day are ignored (the button and the selected
    /// day decide). Returns the entry that was created or added to, and the ticket lines
    /// that got the time when that's where it went.
    pub async fn quick_log(
        &self,
        owner: OwnerId,
        date: Date,
        capture: &Capture,
        minutes: Minutes,
        add_to: Option<bool>,
    ) -> Result<QuickLogged> {
        // "Add to …?" (round 15): a line naming nowhere follows the same work, when it was
        // logged on the day or the answer was "Add to it".
        let same_target = if capture.target() == EntryTarget::None {
            let same = self.same_work(owner, date, &capture.description).await?;
            same_work_target(same.as_ref(), add_to)
        } else {
            None
        };
        let day: Vec<DayEntry> = self
            .list_entries(owner, date, date)
            .await?
            .into_iter()
            .map(|r| DayEntry {
                id: r.entry.id,
                description: r.entry.description,
                tickets: r.tickets.into_iter().map(|t| t.ticket_number).collect(),
                is_tray: r.is_tray,
            })
            .collect();
        let mut tx = self.write_tx().await?;
        let mut past = Self::past_use(&mut tx, owner, &capture.tickets).await?;
        if let Some(target) = same_target {
            match past.as_mut() {
                Some(p) => p.target = target,
                None => {
                    past = Some(PastUse {
                        description: String::new(),
                        target,
                    })
                }
            }
        }
        let tray: Vec<(String, Minutes)> = tray_items(&mut tx, owner, date)
            .await?
            .into_iter()
            .map(|i| (i.ticket_number, i.minutes))
            .collect();
        let mut lines = Vec::new();
        let mut made = false;
        let id = match plan_quick_log(capture, minutes, &day, &tray, past.as_ref())? {
            QuickLogPlan::Tray { lines: add, home } => {
                for (ticket, minutes) in add {
                    lines.push(log_on_line(&mut tx, owner, date, &ticket, minutes, home).await?);
                }
                sync_tray(&mut tx, owner, date).await?;
                rollup_of(&mut tx, owner, date, lines[0].id).await?
            }
            QuickLogPlan::AddTo {
                entry,
                minutes,
                new_tickets,
            } => {
                let (current, _) = fetch_entry(&mut tx, owner, entry).await?;
                set_minutes(&mut tx, owner, entry, current.minutes + minutes).await?;
                let existing: Vec<String> = entry_tickets(&mut tx, owner, entry)
                    .await?
                    .into_iter()
                    .map(|t| t.ticket_number)
                    .collect();
                let added = add_tickets(&existing, &new_tickets.join("\n"))?;
                insert_tickets(&mut tx, owner, entry, &added).await?;
                entry
            }
            QuickLogPlan::Create {
                description,
                target,
                minutes,
                tickets,
            } => {
                let input = EntryInput {
                    date,
                    minutes,
                    description,
                    project: match target {
                        EntryTarget::Project(p) => Some(p),
                        _ => None,
                    },
                    recurring: match target {
                        EntryTarget::Recurring(r) => Some(r),
                        _ => None,
                    },
                    category: None,
                    next_step: None,
                    timesheet_code_id: None,
                };
                made = true;
                create_entry_in(&mut tx, owner, &input, &tickets.join("\n")).await?
            }
        };
        let entry = entry_record(&mut tx, owner, id).await?;
        tx.commit().await?;
        Ok(QuickLogged { entry, made, lines })
    }

    // ---------- the Done tickets tray ----------

    /// One day's tray.
    pub async fn tray_day(&self, owner: OwnerId, date: Date) -> Result<TrayDay> {
        let mut conn = self.pool.acquire().await?;
        tray_day_in(&mut conn, owner, date).await
    }

    /// Paste tickets into a day's tray (multi-paste splits, repeats skipped);
    /// each gets 15 minutes and starts still open (`NEW_TICKET_DONE`). A ticket seen on an
    /// earlier day keeps its notepad and project. The roll-ups follow.
    pub async fn tray_add(&self, owner: OwnerId, date: Date, text: &str) -> Result<TrayDay> {
        let mut tx = self.write_tx().await?;
        let existing: Vec<String> = tray_items(&mut tx, owner, date)
            .await?
            .into_iter()
            .map(|i| i.ticket_number)
            .collect();
        let added = new_tray_tickets(&existing, text)?;
        for t in &added {
            insert_tray_row(&mut tx, owner, date, t).await?;
        }
        sync_tray(&mut tx, owner, date).await?;
        let day = tray_day_in(&mut tx, owner, date).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Live Done tickets from `from` to `to` (inclusive), by date.
    pub async fn tray_between(
        &self,
        owner: OwnerId,
        from: Date,
        to: Date,
    ) -> Result<Vec<TrayItem>> {
        let rows = sqlx::query(concat!(
            "SELECT ",
            tray_columns!(),
            " FROM ticket_tray WHERE owner_id = $1 AND date >= $2 AND date <= $3 \
             AND deleted_at IS NULL ORDER BY date, id"
        ))
        .bind(owner.to_string())
        .bind(format_date(from))
        .bind(format_date(to))
        .fetch_all(&self.pool)
        .await?;
        rows.iter().map(tray_from_row).collect()
    }

    /// One live Done ticket, or None.
    pub async fn tray_item(&self, owner: OwnerId, id: TrayItemId) -> Result<Option<TrayItem>> {
        let row = sqlx::query(concat!(
            "SELECT ",
            tray_columns!(),
            " FROM ticket_tray WHERE owner_id = $1 AND id = $2 AND deleted_at IS NULL"
        ))
        .bind(owner.to_string())
        .bind(id.to_string())
        .fetch_optional(&self.pool)
        .await?;
        row.as_ref().map(tray_from_row).transpose()
    }

    /// Change one tray ticket's minutes (0 to 480).
    pub async fn tray_set_minutes(
        &self,
        owner: OwnerId,
        id: TrayItemId,
        minutes: u32,
    ) -> Result<TrayDay> {
        let minutes = validate_tray_minutes(minutes)?;
        let mut tx = self.write_tx().await?;
        let date = tray_item_date(&mut tx, owner, id, true).await?;
        set_line_minutes(&mut tx, owner, id, minutes).await?;
        sync_tray(&mut tx, owner, date).await?;
        let day = tray_day_in(&mut tx, owner, date).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Set or clear a tray ticket's notepad (the same notepad on every day it's on). `was` as
    /// in [`Self::set_entry_notes`].
    pub async fn tray_set_note(
        &self,
        owner: OwnerId,
        id: TrayItemId,
        note: &str,
        was: Option<&str>,
    ) -> Result<TrayDay> {
        let mut tx = self.write_tx().await?;
        if was.is_some() {
            let now = live_tray_item(&mut tx, owner, id).await?;
            not_newer(was, now.note.as_deref(), note)?;
        }
        let note = clean_tray_note(note)?;
        let date = tray_item_date(&mut tx, owner, id, true).await?;
        set_tray_note_in(&mut tx, owner, id, note.as_deref()).await?;
        let day = tray_day_in(&mut tx, owner, date).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Put a note on a tray ticket (one card per ticket, 18 Nov): its words go into the
    /// ticket's notepad, under what's there (see `shiftbook_core::notes::note_into_notepad`),
    /// and the note moves to the archive in the same step. Undo is setting the notepad back
    /// and taking the note out of the archive.
    pub async fn note_to_ticket(
        &self,
        owner: OwnerId,
        note: NoteId,
        id: TrayItemId,
    ) -> Result<TrayDay> {
        let n = self.get_note(owner, note).await?;
        // A wiki page or a MOP isn't a loose note to fold into a notepad.
        if !goes_on_ticket(n.kind) {
            return Err(StorageError::NotFound);
        }
        let mut tx = self.write_tx().await?;
        let item = live_tray_item(&mut tx, owner, id).await?;
        let merged = note_into_notepad(item.note.as_deref(), &n.title, &n.body);
        let merged = clean_tray_note(&merged)?;
        set_tray_note_in(&mut tx, owner, id, merged.as_deref()).await?;
        let now = now_text();
        sqlx::query(
            "UPDATE notes SET archived_at = $1, updated_at = $1 \
             WHERE id = $2 AND owner_id = $3 AND deleted_at IS NULL",
        )
        .bind(&now)
        .bind(note.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        let day = tray_day_in(&mut tx, owner, item.date).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Tick a tray ticket done, or untick it to keep it open. It's its item that changes
    /// (round 15): ticking finishes the ticket everywhere it appears, unticking reopens it
    /// from this day on.
    pub async fn tray_set_done(
        &self,
        owner: OwnerId,
        id: TrayItemId,
        done: bool,
    ) -> Result<TrayDay> {
        let mut tx = self.write_tx().await?;
        let item = live_tray_item(&mut tx, owner, id).await?;
        match tray_row_item(&mut tx, owner, &id.to_string()).await? {
            Some(of) => set_item_done(&mut tx, owner, of, done, item.date).await?,
            None => {
                sqlx::query(
                    "UPDATE ticket_tray SET done = $1, updated_at = $2 WHERE id = $3 \
                     AND owner_id = $4",
                )
                .bind(done)
                .bind(now_text())
                .bind(id.to_string())
                .bind(owner.to_string())
                .execute(&mut *tx)
                .await?;
            }
        }
        if done {
            // A ticket ticked done joins the Desk's "Done today" pile, so it gives up the spot
            // it had (unless it's in the Archive).
            sqlx::query(
                "UPDATE canvas_cards SET deleted_at = $1, updated_at = $1 \
                 WHERE owner_id = $2 AND record_kind = 'tray' AND record_id = $3 \
                 AND drawer IS NULL AND deleted_at IS NULL",
            )
            .bind(now_text())
            .bind(owner.to_string())
            .bind(id.to_string())
            .execute(&mut *tx)
            .await?;
        }
        let day = tray_day_in(&mut tx, owner, item.date).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Give a tray ticket a project (its minutes then count under it), or `None` to put
    /// it back in the day's plain "Tickets" entry.
    pub async fn tray_set_project(
        &self,
        owner: OwnerId,
        id: TrayItemId,
        project: Option<ProjectId>,
    ) -> Result<TrayDay> {
        let mut tx = self.write_tx().await?;
        if let Some(p) = project {
            project_exists(&mut tx, owner, p).await?;
        }
        let day = tray_set_home(&mut tx, owner, id, tray_home(project, None)).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Let a tray ticket's minutes count under a repeating thing (round 15), or `None` to put
    /// it back in the day's plain "Tickets" entry. It leaves any project.
    pub async fn tray_set_recurring(
        &self,
        owner: OwnerId,
        id: TrayItemId,
        recurring: Option<RecurringTaskId>,
    ) -> Result<TrayDay> {
        let mut tx = self.write_tx().await?;
        if let Some(r) = recurring {
            recurring_exists(&mut tx, owner, r).await?;
        }
        let day = tray_set_home(&mut tx, owner, id, tray_home(None, recurring)).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Every still-open ticket with each day it is open on, up to and including `date`
    /// (tray rows and tickets on the user's entries), for how long each has been open
    /// (`shiftbook_core::tray::open_ages`).
    pub async fn open_ticket_days(
        &self,
        owner: OwnerId,
        date: Date,
    ) -> Result<Vec<(String, Date)>> {
        let mut conn = self.pool.acquire().await?;
        let mut open: Vec<(String, Date)> = Vec::new();
        let rows = sqlx::query(
            "SELECT ticket_number, date FROM ticket_tray WHERE owner_id = $1 AND done = FALSE \
             AND date <= $2 AND deleted_at IS NULL ORDER BY date, id",
        )
        .bind(owner.to_string())
        .bind(format_date(date))
        .fetch_all(&mut *conn)
        .await?;
        for row in &rows {
            open.push((
                row.try_get("ticket_number")?,
                corrupt_date(row.try_get("date")?)?,
            ));
        }
        let rows = sqlx::query(
            "SELECT t.ticket_number, e.date FROM tickets t \
             JOIN time_entries e ON e.id = t.time_entry_id \
             WHERE t.owner_id = $1 AND e.owner_id = $1 AND t.done = FALSE AND e.date <= $2 \
             AND t.deleted_at IS NULL AND e.deleted_at IS NULL AND e.source IS NULL \
             ORDER BY e.date, t.created_at, t.id",
        )
        .bind(owner.to_string())
        .bind(format_date(date))
        .fetch_all(&mut *conn)
        .await?;
        for row in &rows {
            open.push((
                row.try_get("ticket_number")?,
                corrupt_date(row.try_get("date")?)?,
            ));
        }
        Ok(open)
    }

    /// Still-open tickets from before `date` that come back in its tray (latest day per
    /// ticket, oldest first), leaving out tickets already in that day's tray. Tray rows and
    /// tickets on the user's entries both count (round 14: an entry's ticket starts still
    /// open too); a ticket on both on its latest day shows as the tray row.
    pub async fn tray_carried(&self, owner: OwnerId, date: Date) -> Result<Vec<CarriedTicket>> {
        let mut conn = self.pool.acquire().await?;
        let rows = sqlx::query(concat!(
            "SELECT ",
            tray_columns!(),
            " FROM ticket_tray WHERE owner_id = $1 AND done = FALSE AND date < $2 \
             AND deleted_at IS NULL ORDER BY date, id"
        ))
        .bind(owner.to_string())
        .bind(format_date(date))
        .fetch_all(&mut *conn)
        .await?;
        let mut open: Vec<CarriedTicket> = rows
            .iter()
            .map(|r| {
                Ok(CarriedTicket {
                    item: tray_from_row(r)?,
                    entry: None,
                    snoozed_until: None,
                })
            })
            .collect::<Result<_>>()?;
        // Tickets on the user's own entries (the roll-ups only mirror the tray).
        let rows = sqlx::query(
            "SELECT t.id, t.ticket_number, t.note, t.created_at, t.updated_at, \
             e.id AS entry_id, e.date, e.description FROM tickets t \
             JOIN time_entries e ON e.id = t.time_entry_id \
             WHERE t.owner_id = $1 AND e.owner_id = $1 AND t.done = FALSE AND e.date < $2 \
             AND t.deleted_at IS NULL AND e.deleted_at IS NULL AND e.source IS NULL \
             ORDER BY e.date, t.created_at, t.id",
        )
        .bind(owner.to_string())
        .bind(format_date(date))
        .fetch_all(&mut *conn)
        .await?;
        for row in &rows {
            open.push(CarriedTicket {
                item: TrayItem {
                    id: TrayItemId::from_uuid(parse_uuid(row.try_get("id")?)?),
                    owner_id: owner,
                    date: corrupt_date(row.try_get("date")?)?,
                    ticket_number: row.try_get("ticket_number")?,
                    minutes: Minutes(0),
                    note: row.try_get("note")?,
                    done: false,
                    project_id: None,
                    recurring_id: None,
                    created_at: parse_ts(row.try_get("created_at")?)?,
                    updated_at: parse_ts(row.try_get("updated_at")?)?,
                    deleted_at: None,
                },
                entry: Some((
                    TimeEntryId::from_uuid(parse_uuid(row.try_get("entry_id")?)?),
                    row.try_get("description")?,
                )),
                snoozed_until: None,
            });
        }
        let today: Vec<String> = tray_items(&mut conn, owner, date)
            .await?
            .into_iter()
            .map(|i| i.ticket_number)
            .collect();
        let pairs: Vec<(&str, Date)> = open
            .iter()
            .map(|c| (c.item.ticket_number.as_str(), c.item.date))
            .collect();
        let snoozes = crate::comeback::ticket_snoozes(&mut conn, owner).await?;
        Ok(carried_open(&pairs, &today, date)
            .into_iter()
            .map(|i| {
                let mut c = open[i].clone();
                let snooze = snoozes
                    .iter()
                    .find(|(t, _)| t.eq_ignore_ascii_case(&c.item.ticket_number))
                    .map(|(_, s)| *s);
                c.snoozed_until = snoozed_until(snooze, c.item.date, date);
                c
            })
            .collect())
    }

    /// The days from `from` to `to` that have something logged (round 21, time off).
    pub async fn logged_days(&self, owner: OwnerId, from: Date, to: Date) -> Result<Vec<Date>> {
        let mut conn = self.pool.acquire().await?;
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT date FROM time_entries WHERE owner_id = $1 AND date >= $2 \
             AND date <= $3 AND deleted_at IS NULL ORDER BY date",
        )
        .bind(owner.to_string())
        .bind(format_date(from))
        .bind(format_date(to))
        .fetch_all(&mut *conn)
        .await?;
        rows.iter().map(|d| Ok(parse_date(d)?)).collect()
    }

    /// Book days off (round 21): each day gets a "Holiday" entry with its minutes, on the
    /// time-off code when one is set, and the mark that makes it a day off. All of them or
    /// none. Returns the new entries in the order given.
    pub async fn book_days_off(
        &self,
        owner: OwnerId,
        days: &[(Date, Minutes)],
    ) -> Result<Vec<TimeEntryId>> {
        let wanted = self.prefs(owner).await?.time_off_code;
        let mut tx = self.write_tx().await?;
        // A code that has been deleted since it was chosen is just left off.
        let code = match wanted {
            Some(c) if code_exists(&mut tx, owner, c).await.is_ok() => Some(c),
            _ => None,
        };
        let now = now_text();
        let mut ids = Vec::with_capacity(days.len());
        for &(date, minutes) in days {
            let input = EntryInput {
                date,
                minutes,
                description: TIME_OFF_TITLE.to_string(),
                project: None,
                recurring: None,
                category: None,
                next_step: None,
                timesheet_code_id: code,
            };
            let entry = checked_entry(owner, &input)?;
            insert_entry(&mut tx, &entry, None, None).await?;
            sqlx::query(
                "INSERT INTO days_off (id, owner_id, entry_id, created_at, updated_at, \
                 deleted_at) VALUES ($1, $2, $3, $4, $4, NULL)",
            )
            .bind(Uuid::now_v7().to_string())
            .bind(owner.to_string())
            .bind(entry.id.to_string())
            .bind(&now)
            .execute(&mut *tx)
            .await?;
            ids.push(entry.id);
        }
        tx.commit().await?;
        Ok(ids)
    }

    /// The live entries that make `date` a day off.
    pub async fn day_off_entries(&self, owner: OwnerId, date: Date) -> Result<Vec<TimeEntryId>> {
        let mut conn = self.pool.acquire().await?;
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT e.id FROM days_off d JOIN time_entries e ON e.id = d.entry_id \
             WHERE d.owner_id = $1 AND e.owner_id = $1 AND d.deleted_at IS NULL \
             AND e.deleted_at IS NULL AND e.date = $2 ORDER BY e.id",
        )
        .bind(owner.to_string())
        .bind(format_date(date))
        .fetch_all(&mut *conn)
        .await?;
        rows.iter().map(|id| Ok(parse_uuid(id)?.into())).collect()
    }

    /// The days off from `from` to `to`: the days of live entries booked as time off.
    pub async fn days_off(&self, owner: OwnerId, from: Date, to: Date) -> Result<Vec<Date>> {
        let mut conn = self.pool.acquire().await?;
        let rows: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT e.date FROM days_off d JOIN time_entries e ON e.id = d.entry_id \
             WHERE d.owner_id = $1 AND e.owner_id = $1 AND d.deleted_at IS NULL \
             AND e.deleted_at IS NULL AND e.date >= $2 AND e.date <= $3 ORDER BY e.date",
        )
        .bind(owner.to_string())
        .bind(format_date(from))
        .bind(format_date(to))
        .fetch_all(&mut *conn)
        .await?;
        rows.iter().map(|d| Ok(parse_date(d)?)).collect()
    }

    /// Carry a still-open ticket into `date`'s tray: a new open row with 15 minutes, its
    /// notepad and its project. Already there: nothing changes.
    pub async fn tray_carry(&self, owner: OwnerId, id: TrayItemId, date: Date) -> Result<TrayDay> {
        let mut tx = self.write_tx().await?;
        let item = live_tray_item(&mut tx, owner, id).await?;
        let there = tray_items(&mut tx, owner, date)
            .await?
            .iter()
            .any(|i| i.ticket_number.eq_ignore_ascii_case(&item.ticket_number));
        if !there {
            insert_tray_row(&mut tx, owner, date, &item.ticket_number).await?;
            sync_tray(&mut tx, owner, date).await?;
        }
        let day = tray_day_in(&mut tx, owner, date).await?;
        tx.commit().await?;
        Ok(day)
    }

    /// Take a ticket out of the tray (soft delete).
    pub async fn tray_remove(&self, owner: OwnerId, id: TrayItemId) -> Result<TrayDay> {
        self.tray_set_deleted(owner, id, true).await
    }

    /// Undo [`Self::tray_remove`].
    pub async fn tray_restore(&self, owner: OwnerId, id: TrayItemId) -> Result<TrayDay> {
        self.tray_set_deleted(owner, id, false).await
    }

    async fn tray_set_deleted(
        &self,
        owner: OwnerId,
        id: TrayItemId,
        delete: bool,
    ) -> Result<TrayDay> {
        let mut tx = self.write_tx().await?;
        let date = tray_item_date(&mut tx, owner, id, delete).await?;
        let now = now_text();
        sqlx::query(
            "UPDATE ticket_tray SET deleted_at = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
        )
        .bind(if delete { Some(now.as_str()) } else { None })
        .bind(&now)
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(ref d) if d.is_unique_violation() => {
                StorageError::Duplicate(String::from("That ticket"))
            }
            other => StorageError::Database(other),
        })?;
        if let Some(of) = tray_row_item(&mut tx, owner, &id.to_string()).await? {
            refresh_item(&mut tx, owner, of).await?;
        }
        sync_tray(&mut tx, owner, date).await?;
        let day = tray_day_in(&mut tx, owner, date).await?;
        tx.commit().await?;
        Ok(day)
    }
}
