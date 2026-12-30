//! Items (round 15, step 1): one row per ticket number, which tray rows and entry tickets
//! point at. See `shiftbook_core::items` for the rules. Everything here runs inside the
//! caller's transaction; tray rows and entry tickets keep a copy of the item's done tick and
//! notepad, so the code that reads them is unchanged.
//!
//! A day's "Tickets" roll-up entry only mirrors the tray, so its tickets have no item.

use std::collections::HashMap;

use shiftbook_core::ids::NoteId;
use shiftbook_core::ids::{ItemId, OwnerId, ProjectId, RecurringTaskId};
use shiftbook_core::items::{
    done_from, join_old_numbers, old_numbers_after, parse_old_numbers, reopens, seed_item,
    swap_number, ItemKind, Occurrence,
};
use shiftbook_core::minutes::Minutes;
use shiftbook_core::model::EntryTarget;
use shiftbook_core::notes::join_tags;
use shiftbook_core::samework::{ticket_so_far, SoFar};
use sqlx::sqlite::SqliteConnection;
use sqlx::Row;
use time::Date;

use crate::change::one_ticket;
use crate::notes::NoteInput;
use crate::repo::{now_text, parse_opt_ts, parse_ts, parse_uuid, Result};
use crate::work::{corrupt_date, opt_uuid, sync_tray};

/// What a row copies from its item when it's made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ItemState {
    /// The item.
    pub id: ItemId,
    /// Ticked done.
    pub done: bool,
    /// Its notepad.
    pub note: Option<String>,
    /// The project it was last given.
    pub project: Option<ProjectId>,
    /// The repeating thing it was last filed under (round 15), when it has no project.
    pub recurring: Option<RecurringTaskId>,
}

/// The item for a ticket number (ignoring case), made if there is none yet.
pub(crate) async fn item_for_number(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    number: &str,
) -> Result<ItemState> {
    let row = sqlx::query(
        "SELECT id, done, note, project_id, recurring_id FROM items WHERE owner_id = $1 \
         AND lower(number) = lower($2) AND deleted_at IS NULL",
    )
    .bind(owner.to_string())
    .bind(number)
    .fetch_optional(&mut *conn)
    .await?;
    if let Some(row) = row {
        return Ok(ItemState {
            id: ItemId::from_uuid(parse_uuid(row.try_get("id")?)?),
            done: row.try_get("done")?,
            note: row.try_get("note")?,
            project: opt_uuid(row.try_get("project_id")?)?.map(ProjectId::from_uuid),
            recurring: opt_uuid(row.try_get("recurring_id")?)?.map(RecurringTaskId::from_uuid),
        });
    }
    let id = ItemId::new();
    insert_item(conn, owner, id, number, false, None, None).await?;
    Ok(ItemState {
        id,
        done: false,
        note: None,
        project: None,
        recurring: None,
    })
}

async fn insert_item(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: ItemId,
    number: &str,
    done: bool,
    note: Option<&str>,
    project: Option<ProjectId>,
) -> Result<()> {
    sqlx::query(
        "INSERT INTO items (id, owner_id, kind, number, title, done, note, project_id, \
         created_at, updated_at, deleted_at) VALUES ($1, $2, $3, $4, '', $5, $6, $7, $8, $8, NULL)",
    )
    .bind(id.to_string())
    .bind(owner.to_string())
    .bind(ItemKind::Ticket.as_str())
    .bind(number)
    .bind(done)
    .bind(note)
    .bind(project.map(|p| p.to_string()))
    .bind(now_text())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// An item's live occurrences as (day, done): tray rows, and tickets on the user's live
/// entries.
pub(crate) async fn occurrences(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
) -> Result<Vec<(Date, bool)>> {
    let rows: Vec<(String, bool)> = sqlx::query_as(
        "SELECT date, done FROM ticket_tray WHERE owner_id = $1 AND item_id = $2 \
         AND deleted_at IS NULL \
         UNION ALL \
         SELECT e.date, t.done FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
         WHERE t.owner_id = $1 AND e.owner_id = $1 AND t.item_id = $2 \
         AND t.deleted_at IS NULL AND e.deleted_at IS NULL",
    )
    .bind(owner.to_string())
    .bind(item.to_string())
    .fetch_all(&mut *conn)
    .await?;
    rows.iter()
        .map(|(d, done)| Ok((corrupt_date(d)?, *done)))
        .collect()
}

/// The newest day an item is live on, if any.
pub(crate) async fn newest_day(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
) -> Result<Option<Date>> {
    Ok(occurrences(conn, owner, item)
        .await?
        .into_iter()
        .map(|(d, _)| d)
        .max())
}

/// After occurrences were taken out or brought back: the item's done tick follows its newest
/// live day again (`shiftbook_core::items::done_from`). An item with nothing left keeps it.
pub(crate) async fn refresh_item(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
) -> Result<()> {
    if let Some(done) = done_from(&occurrences(conn, owner, item).await?) {
        sqlx::query(
            "UPDATE items SET done = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4 \
             AND done <> $1",
        )
        .bind(done)
        .bind(now_text())
        .bind(item.to_string())
        .bind(owner.to_string())
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// [`refresh_item`] for every item with a row in `sql`, a query of `item_id`s taking the
/// owner as `$1` and one more value as `$2`.
pub(crate) async fn refresh_items_of(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    sql: &'static str,
    value: &str,
) -> Result<()> {
    let ids: Vec<Option<String>> = sqlx::query_scalar(sql)
        .bind(owner.to_string())
        .bind(value)
        .fetch_all(&mut *conn)
        .await?;
    for id in ids.into_iter().flatten() {
        refresh_item(conn, owner, ItemId::from_uuid(parse_uuid(&id)?)).await?;
    }
    Ok(())
}

/// The item a tray row points at, if it has one.
pub(crate) async fn tray_row_item(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: &str,
) -> Result<Option<ItemId>> {
    let item: Option<Option<String>> =
        sqlx::query_scalar("SELECT item_id FROM ticket_tray WHERE id = $1 AND owner_id = $2")
            .bind(id)
            .bind(owner.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    Ok(opt_uuid(item.flatten())?.map(ItemId::from_uuid))
}

/// The item an entry's ticket points at, if it has one.
pub(crate) async fn ticket_item(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    id: &str,
) -> Result<Option<ItemId>> {
    let item: Option<Option<String>> =
        sqlx::query_scalar("SELECT item_id FROM tickets WHERE id = $1 AND owner_id = $2")
            .bind(id)
            .bind(owner.to_string())
            .fetch_optional(&mut *conn)
            .await?;
    Ok(opt_uuid(item.flatten())?.map(ItemId::from_uuid))
}

/// Tick an item done (every occurrence finishes) or reopen it on `from` (occurrences from
/// that day on reopen; see `shiftbook_core::items::reopens`).
pub(crate) async fn set_item_done(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
    done: bool,
    from: Date,
) -> Result<()> {
    let now = now_text();
    sqlx::query(
        "UPDATE items SET done = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4 \
         AND done <> $1",
    )
    .bind(done)
    .bind(&now)
    .bind(item.to_string())
    .bind(owner.to_string())
    .execute(&mut *conn)
    .await?;
    let tray: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT id, date, done FROM ticket_tray WHERE owner_id = $1 AND item_id = $2",
    )
    .bind(owner.to_string())
    .bind(item.to_string())
    .fetch_all(&mut *conn)
    .await?;
    for (id, date, was) in tray {
        if was != done && (done || reopens(corrupt_date(&date)?, from)) {
            sqlx::query(
                "UPDATE ticket_tray SET done = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
            )
            .bind(done)
            .bind(&now)
            .bind(&id)
            .bind(owner.to_string())
            .execute(&mut *conn)
            .await?;
        }
    }
    let tickets: Vec<(String, String, bool)> = sqlx::query_as(
        "SELECT t.id, e.date, t.done FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
         WHERE t.owner_id = $1 AND e.owner_id = $1 AND t.item_id = $2",
    )
    .bind(owner.to_string())
    .bind(item.to_string())
    .fetch_all(&mut *conn)
    .await?;
    for (id, date, was) in tickets {
        if was != done && (done || reopens(corrupt_date(&date)?, from)) {
            sqlx::query(
                "UPDATE tickets SET done = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
            )
            .bind(done)
            .bind(&now)
            .bind(&id)
            .bind(owner.to_string())
            .execute(&mut *conn)
            .await?;
        }
    }
    Ok(())
}

/// Write an item's notepad, and its copy on every row that points at it.
pub(crate) async fn set_item_note(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
    note: Option<&str>,
) -> Result<()> {
    let now = now_text();
    for table in [
        "UPDATE items SET note = $1, updated_at = $2 WHERE owner_id = $3 AND id = $4",
        "UPDATE ticket_tray SET note = $1, updated_at = $2 WHERE owner_id = $3 AND item_id = $4",
        "UPDATE tickets SET note = $1, updated_at = $2 WHERE owner_id = $3 AND item_id = $4",
    ] {
        sqlx::query(table)
            .bind(note)
            .bind(&now)
            .bind(owner.to_string())
            .bind(item.to_string())
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// Remember the project or repeating thing an item was last given: its next tray rows
/// start with it.
pub(crate) async fn set_item_home(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
    home: Option<EntryTarget>,
) -> Result<()> {
    let (project, recurring) = match home {
        Some(EntryTarget::Project(p)) => (Some(p.to_string()), None),
        Some(EntryTarget::Recurring(r)) => (None, Some(r.to_string())),
        _ => (None, None),
    };
    sqlx::query(
        "UPDATE items SET project_id = $1, recurring_id = $2, updated_at = $3 \
         WHERE id = $4 AND owner_id = $5",
    )
    .bind(project)
    .bind(recurring)
    .bind(now_text())
    .bind(item.to_string())
    .bind(owner.to_string())
    .execute(&mut *conn)
    .await?;
    Ok(())
}

/// Bring every copy of an item back in step after rows came in from elsewhere (a sync file):
/// its done tick follows its newest live day, a done item finishes every row, and every row
/// shows the item's notepad. Rows already in step aren't touched, so their `updated_at` stays.
pub(crate) async fn repair_item(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
) -> Result<()> {
    refresh_item(conn, owner, item).await?;
    let (done, note): (bool, Option<String>) =
        sqlx::query_as("SELECT done, note FROM items WHERE id = $1 AND owner_id = $2")
            .bind(item.to_string())
            .bind(owner.to_string())
            .fetch_one(&mut *conn)
            .await?;
    if done {
        set_item_done(conn, owner, item, true, Date::MIN).await?;
    }
    let now = now_text();
    for sql in [
        "UPDATE ticket_tray SET note = $1, updated_at = $2 WHERE owner_id = $3 AND item_id = $4 \
         AND COALESCE(note, '') <> COALESCE($1, '')",
        "UPDATE tickets SET note = $1, updated_at = $2 WHERE owner_id = $3 AND item_id = $4 \
         AND COALESCE(note, '') <> COALESCE($1, '')",
    ] {
        sqlx::query(sql)
            .bind(note.as_deref())
            .bind(&now)
            .bind(owner.to_string())
            .bind(item.to_string())
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// One row with no item yet.
struct Loose {
    tray: bool,
    id: String,
    number: String,
    date: Date,
    updated_at: time::OffsetDateTime,
    live: bool,
    done: bool,
    note: Option<String>,
    project: Option<ProjectId>,
}

/// Link every tray row and entry ticket that has no item yet (rows from before items, or
/// brought back by a restore). A number with no item gets one, seeded from its rows; when the
/// new item is done, its rows that were still open are finished too, and every row takes the
/// merged notepad. A number that already has an item just joins it. Safe to run again.
pub(crate) async fn link_items(conn: &mut SqliteConnection, owner: OwnerId) -> Result<()> {
    let rows = sqlx::query(
        "SELECT 1 AS tray, id, ticket_number, date, updated_at, deleted_at, done, note, \
         project_id FROM ticket_tray WHERE owner_id = $1 AND item_id IS NULL \
         UNION ALL \
         SELECT 0 AS tray, t.id, t.ticket_number, e.date, t.updated_at, \
         COALESCE(t.deleted_at, e.deleted_at) AS deleted_at, t.done, t.note, NULL AS project_id \
         FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
         WHERE t.owner_id = $1 AND e.owner_id = $1 AND t.item_id IS NULL AND e.source IS NULL",
    )
    .bind(owner.to_string())
    .fetch_all(&mut *conn)
    .await?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut groups: HashMap<String, Vec<Loose>> = HashMap::new();
    for row in &rows {
        let number: String = row.try_get("ticket_number")?;
        let tray: i64 = row.try_get("tray")?;
        let loose = Loose {
            tray: tray == 1,
            id: row.try_get("id")?,
            date: corrupt_date(row.try_get("date")?)?,
            updated_at: parse_ts(row.try_get("updated_at")?)?,
            live: parse_opt_ts(row.try_get("deleted_at")?)?.is_none(),
            done: row.try_get("done")?,
            note: row.try_get("note")?,
            project: opt_uuid(row.try_get("project_id")?)?.map(ProjectId::from_uuid),
            number,
        };
        groups
            .entry(loose.number.to_lowercase())
            .or_default()
            .push(loose);
    }
    let mut keys: Vec<String> = groups.keys().cloned().collect();
    keys.sort();
    for key in keys {
        let group = &groups[&key];
        let existing: Option<String> = sqlx::query_scalar(
            "SELECT id FROM items WHERE owner_id = $1 AND lower(number) = lower($2) \
             AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .bind(&group[0].number)
        .fetch_optional(&mut *conn)
        .await?;
        let (item, seeded) = match existing {
            Some(id) => (ItemId::from_uuid(parse_uuid(&id)?), None),
            None => {
                let occurrences: Vec<Occurrence<'_>> = group
                    .iter()
                    .map(|r| Occurrence {
                        date: r.date,
                        updated_at: r.updated_at,
                        live: r.live,
                        done: r.done,
                        note: r.note.as_deref(),
                        project: r.tray.then_some(r.project),
                    })
                    .collect();
                let seed = seed_item(&occurrences);
                // The number as written on its newest row.
                let newest = group
                    .iter()
                    .max_by_key(|r| (r.date, r.updated_at))
                    .map_or(group[0].number.as_str(), |r| r.number.as_str());
                let id = ItemId::new();
                insert_item(
                    conn,
                    owner,
                    id,
                    newest,
                    seed.done,
                    seed.note.as_deref(),
                    seed.project,
                )
                .await?;
                (id, Some(seed))
            }
        };
        for r in group {
            let sql = if r.tray {
                "UPDATE ticket_tray SET item_id = $1 WHERE id = $2 AND owner_id = $3"
            } else {
                "UPDATE tickets SET item_id = $1 WHERE id = $2 AND owner_id = $3"
            };
            sqlx::query(sql)
                .bind(item.to_string())
                .bind(&r.id)
                .bind(owner.to_string())
                .execute(&mut *conn)
                .await?;
        }
        if let Some(seed) = seeded {
            if seed.done {
                let last = group.iter().map(|r| r.date).max().unwrap_or(Date::MIN);
                set_item_done(conn, owner, item, true, last).await?;
            }
            set_item_note(conn, owner, item, seed.note.as_deref()).await?;
        }
    }
    Ok(())
}

/// A ticket's item with its time so far (round 15, card r15-things): for a known ticket in
/// Log work and the tray, and for the Items view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemSummary {
    /// The item.
    pub id: ItemId,
    /// The ticket number as first written.
    pub number: String,
    /// The latest title of work it was on ("" when only in the tray).
    pub title: String,
    /// Ticked done.
    pub done: bool,
    /// Its notepad.
    pub note: Option<String>,
    /// The project it shows under: the one it was last given, else the project of the latest
    /// work it was logged on (`shiftbook_core::items::shown_project`).
    pub project: Option<ProjectId>,
    /// The repeating thing it was last filed under, when it has no project.
    pub recurring: Option<RecurringTaskId>,
    /// When it was worked and how long, if it's on anything.
    pub so_far: Option<SoFar>,
    /// The cards it's on, latest first: `tray:id` for tray rows, `entry:id` for entries.
    pub cards: Vec<String>,
}

impl crate::SqliteStore {
    /// Every ticket item still on some day, with its time so far; with `numbers`, only those
    /// tickets
    /// (ignoring case).
    pub async fn item_summaries(
        &self,
        owner: OwnerId,
        numbers: Option<&[String]>,
    ) -> Result<Vec<ItemSummary>> {
        let mut conn = self.pool.acquire().await?;
        let rows = sqlx::query(
            "SELECT id, number, done, note, project_id, recurring_id FROM items \
             WHERE owner_id = $1 AND kind = 'ticket' AND number IS NOT NULL \
             AND deleted_at IS NULL ORDER BY created_at, id",
        )
        .bind(owner.to_string())
        .fetch_all(&mut *conn)
        .await?;
        let wanted = |n: &str| {
            numbers.is_none_or(|list| list.iter().any(|w| w.trim().eq_ignore_ascii_case(n)))
        };
        let mut items: Vec<ItemSummary> = Vec::new();
        for row in &rows {
            let number: String = row.try_get("number")?;
            if !wanted(&number) {
                continue;
            }
            items.push(ItemSummary {
                id: ItemId::from_uuid(parse_uuid(row.try_get("id")?)?),
                number,
                title: String::new(),
                done: row.try_get("done")?,
                note: row.try_get("note")?,
                project: opt_uuid(row.try_get("project_id")?)?.map(ProjectId::from_uuid),
                recurring: opt_uuid(row.try_get("recurring_id")?)?.map(RecurringTaskId::from_uuid),
                so_far: None,
                cards: Vec::new(),
            });
        }
        if items.is_empty() {
            return Ok(items);
        }
        // (item, date, minutes, title, card, the entry's project): tray rows, then entries
        // (not the roll-ups, which only mirror the tray).
        let worked: Vec<(String, String, i64, String, String, String)> = sqlx::query_as(
            "SELECT item_id, date, minutes, '', 'tray:' || id, '' FROM ticket_tray \
             WHERE owner_id = $1 AND item_id IS NOT NULL AND deleted_at IS NULL \
             UNION ALL \
             SELECT t.item_id, e.date, e.minutes, e.description, 'entry:' || e.id, \
             CASE WHEN e.target_type = 'project' THEN e.target_id ELSE '' END FROM tickets t \
             JOIN time_entries e ON e.id = t.time_entry_id \
             WHERE t.owner_id = $1 AND e.owner_id = $1 AND t.item_id IS NOT NULL \
             AND t.deleted_at IS NULL AND e.deleted_at IS NULL \
             AND COALESCE(e.source, '') <> 'tray'",
        )
        .bind(owner.to_string())
        .fetch_all(&mut *conn)
        .await?;
        // Per item: (day, minutes) worked, the latest (day, title), (day, card), and each
        // entry's (day, project).
        type Worked = (
            Vec<(Date, Minutes)>,
            Option<(Date, String)>,
            Vec<(Date, String)>,
            Vec<(Date, Option<ProjectId>)>,
        );
        let mut by_item: HashMap<String, Worked> = HashMap::new();
        for (item, date, minutes, title, card, project) in worked {
            let date = corrupt_date(&date)?;
            let slot = by_item.entry(item).or_default();
            slot.0
                .push((date, Minutes(u32::try_from(minutes).unwrap_or(0))));
            if card.starts_with("entry:") {
                let project = opt_uuid(Some(project).filter(|p| !p.is_empty()))?;
                slot.3.push((date, project.map(ProjectId::from_uuid)));
            }
            slot.2.push((date, card));
            if !title.trim().is_empty() && slot.1.as_ref().is_none_or(|(d, _)| date >= *d) {
                slot.1 = Some((date, title));
            }
        }
        // A ticket with nothing left on any day (taken out, or a typo) isn't shown.
        items.retain(|i| by_item.contains_key(&i.id.to_string()));
        for item in &mut items {
            if let Some((rows, title, cards, projects)) = by_item.get_mut(&item.id.to_string()) {
                // A ticket with no project of its own shows under its latest work's (round 21).
                item.project = shiftbook_core::items::shown_project(
                    item.project,
                    item.recurring.is_some(),
                    projects,
                );
                item.so_far = ticket_so_far(rows);
                cards.sort_by_key(|c| std::cmp::Reverse(c.0));
                item.cards = cards.iter().map(|(_, c)| c.clone()).collect();
                item.title = title.as_ref().map(|(_, t)| t.clone()).unwrap_or_default();
            }
        }
        Ok(items)
    }

    /// The Items view's tick: finish a ticket everywhere, or reopen it from `from` on.
    pub async fn item_set_done(
        &self,
        owner: OwnerId,
        item: ItemId,
        done: bool,
        from: Date,
    ) -> Result<()> {
        let mut tx = self.write_tx().await?;
        let n: i64 = sqlx::query_scalar(
            "SELECT count(*) FROM items WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL",
        )
        .bind(item.to_string())
        .bind(owner.to_string())
        .fetch_one(&mut *tx)
        .await?;
        if n == 0 {
            return Err(crate::StorageError::NotFound);
        }
        set_item_done(&mut tx, owner, item, done, from).await?;
        tx.commit().await?;
        Ok(())
    }

    /// Give a ticket a new number (round 22): its notepad, MOPs, time and days all stay with
    /// it, and every copy of the number (tray rows, tickets on entries, the days' roll-ups)
    /// changes too. With `remember`, the number it leaves is kept with the ticket so it can
    /// still be copied and found; without, as when the change is undone, it's only let go of
    /// the number it goes back to. Whole mentions of the old number in its MOPs' titles and
    /// steps change as well. Returns the new number as stored.
    ///
    /// A number that's already another ticket's is refused ([`StorageError::Duplicate`]),
    /// as are blank text and more than one number.
    pub async fn renumber_ticket(
        &self,
        owner: OwnerId,
        from: &str,
        to: &str,
        remember: bool,
    ) -> Result<String> {
        let to = one_ticket(to)?;
        let mut tx = self.write_tx().await?;
        let row: Option<(String, String, String)> = sqlx::query_as(
            "SELECT id, number, old_numbers FROM items WHERE owner_id = $1 \
             AND lower(number) = lower($2) AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .bind(from.trim())
        .fetch_optional(&mut *tx)
        .await?;
        let (item, number, old) = row.ok_or(crate::StorageError::NotFound)?;
        if number == to {
            return Ok(to);
        }
        let taken: Option<String> = sqlx::query_scalar(
            "SELECT id FROM items WHERE owner_id = $1 AND lower(number) = lower($2) \
             AND deleted_at IS NULL AND id <> $3",
        )
        .bind(owner.to_string())
        .bind(&to)
        .bind(&item)
        .fetch_optional(&mut *tx)
        .await?;
        if taken.is_some() {
            return Err(crate::StorageError::Duplicate(to));
        }
        let old = old_numbers_after(&parse_old_numbers(&old), &number, &to, remember);
        let now = now_text();
        sqlx::query(
            "UPDATE items SET number = $1, old_numbers = $2, updated_at = $3 \
             WHERE id = $4 AND owner_id = $5",
        )
        .bind(&to)
        .bind(join_old_numbers(&old))
        .bind(&now)
        .bind(&item)
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        for sql in [
            "UPDATE ticket_tray SET ticket_number = $1, updated_at = $2 \
             WHERE owner_id = $3 AND item_id = $4",
            "UPDATE tickets SET ticket_number = $1, updated_at = $2 \
             WHERE owner_id = $3 AND item_id = $4",
        ] {
            sqlx::query(sql)
                .bind(&to)
                .bind(&now)
                .bind(owner.to_string())
                .bind(&item)
                .execute(&mut *tx)
                .await?;
        }
        // A snooze is kept by ticket number, so it moves too. One left under the new number
        // belongs to a ticket that is gone.
        sqlx::query(
            "UPDATE ticket_snoozes SET deleted_at = $1, updated_at = $1 WHERE owner_id = $2 \
             AND lower(ticket_number) = lower($3) AND lower(ticket_number) <> lower($4) \
             AND deleted_at IS NULL",
        )
        .bind(&now)
        .bind(owner.to_string())
        .bind(&to)
        .bind(&number)
        .execute(&mut *tx)
        .await?;
        sqlx::query(
            "UPDATE ticket_snoozes SET ticket_number = $1, updated_at = $2 WHERE owner_id = $3 \
             AND lower(ticket_number) = lower($4) AND deleted_at IS NULL",
        )
        .bind(&to)
        .bind(&now)
        .bind(owner.to_string())
        .bind(&number)
        .execute(&mut *tx)
        .await?;
        // Each day's roll-up entry lists its tray's numbers: build them again.
        let days: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT date FROM ticket_tray WHERE owner_id = $1 AND item_id = $2 \
             AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .bind(&item)
        .fetch_all(&mut *tx)
        .await?;
        for day in days {
            sync_tray(&mut tx, owner, corrupt_date(&day)?).await?;
        }
        let mops: Vec<String> = sqlx::query_scalar(
            "SELECT id FROM mop_runs WHERE owner_id = $1 AND item_id = $2 AND deleted_at IS NULL \
             UNION SELECT mop_id FROM mop_tickets WHERE owner_id = $1 AND item_id = $2 \
             AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .bind(&item)
        .fetch_all(&mut *tx)
        .await?;
        tx.commit().await?;
        // The MOPs' words go through the usual save, so each keeps its earlier version.
        for id in mops {
            let id = NoteId::from_uuid(parse_uuid(&id)?);
            let Ok(note) = self.get_note(owner, id).await else {
                continue;
            };
            let title = swap_number(&note.title, &number, &to);
            let body = swap_number(&note.body, &number, &to);
            if title == note.title && body == note.body {
                continue;
            }
            let input = NoteInput {
                kind: note.kind,
                title,
                body,
                project: note.project_id,
                tags: join_tags(&note.tags),
                template: note.template,
            };
            self.update_note(owner, id, &input).await?;
        }
        Ok(to)
    }

    /// Tickets that had other numbers before: (number now, earlier numbers oldest first).
    pub async fn ticket_old_numbers(&self, owner: OwnerId) -> Result<Vec<(String, Vec<String>)>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT number, old_numbers FROM items WHERE owner_id = $1 AND number IS NOT NULL \
             AND old_numbers <> '' AND deleted_at IS NULL ORDER BY number",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|(n, old)| (n, parse_old_numbers(&old)))
            .collect())
    }
}

/// Test-only check that every copy of a ticket agrees with its item, and that every day's
/// roll-up entries match its tray (see the review in DECISIONS.md, 27 Oct). Run it at the end
/// of a test after any mix of actions.
#[cfg(test)]
pub(crate) async fn assert_in_step(store: &crate::SqliteStore, owner: OwnerId) {
    let pool = store.pool();
    let me = owner.to_string();
    // Every live ticket on a tray day or a user's entry belongs to an item.
    let loose: i64 = sqlx::query_scalar(
        "SELECT (SELECT count(*) FROM ticket_tray WHERE owner_id = $1 AND deleted_at IS NULL \
         AND item_id IS NULL) + (SELECT count(*) FROM tickets t JOIN time_entries e \
         ON e.id = t.time_entry_id WHERE t.owner_id = $1 AND t.deleted_at IS NULL \
         AND e.deleted_at IS NULL AND e.source IS NULL AND t.item_id IS NULL)",
    )
    .bind(&me)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(loose, 0, "tickets with no item");

    // (item, day, updated, done, note, item done, item note) for every live occurrence.
    type Row = (
        String,
        String,
        String,
        bool,
        Option<String>,
        bool,
        Option<String>,
    );
    let rows: Vec<Row> = sqlx::query_as(
        "SELECT i.id, r.date, r.updated_at, r.done, r.note, i.done, i.note \
             FROM ticket_tray r JOIN items i ON i.id = r.item_id \
             WHERE r.owner_id = $1 AND r.deleted_at IS NULL AND i.deleted_at IS NULL \
             UNION ALL \
             SELECT i.id, e.date, t.updated_at, t.done, t.note, i.done, i.note \
             FROM tickets t JOIN time_entries e ON e.id = t.time_entry_id \
             JOIN items i ON i.id = t.item_id \
             WHERE t.owner_id = $1 AND t.deleted_at IS NULL AND e.deleted_at IS NULL \
             AND i.deleted_at IS NULL",
    )
    .bind(&me)
    .fetch_all(pool)
    .await
    .unwrap();
    let mut newest: HashMap<String, (String, Vec<bool>, bool)> = HashMap::new();
    for (item, date, _, done, note, item_done, item_note) in &rows {
        assert_eq!(note, item_note, "a copy of {item}'s notepad differs");
        if *item_done {
            assert!(done, "{item} is done but its row on {date} is open");
        }
        let slot = newest
            .entry(item.clone())
            .or_insert_with(|| (date.clone(), Vec::new(), *item_done));
        if *date > slot.0 {
            *slot = (date.clone(), Vec::new(), *item_done);
        }
        if *date == slot.0 {
            slot.1.push(*done);
        }
    }
    for (item, (date, dones, item_done)) in &newest {
        assert!(
            dones.iter().all(|d| d == item_done),
            "{item}: its newest day {date} says {dones:?} but the item says {item_done}"
        );
    }

    // Each day's roll-ups hold exactly its tray: (day, project, repeating thing, minutes).
    let mut tray: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT date, COALESCE(project_id, ''), COALESCE(recurring_id, ''), sum(minutes) \
         FROM ticket_tray WHERE owner_id = $1 AND deleted_at IS NULL \
         GROUP BY date, COALESCE(project_id, ''), COALESCE(recurring_id, '')",
    )
    .bind(&me)
    .fetch_all(pool)
    .await
    .unwrap();
    let mut rollups: Vec<(String, String, String, i64)> = sqlx::query_as(
        "SELECT date, COALESCE(tray_project_id, ''), \
         CASE WHEN tray_project_id IS NULL AND target_type = 'recurring' THEN target_id \
         ELSE '' END, minutes FROM time_entries \
         WHERE owner_id = $1 AND source = 'tray' AND deleted_at IS NULL",
    )
    .bind(&me)
    .fetch_all(pool)
    .await
    .unwrap();
    tray.sort();
    rollups.sort();
    assert_eq!(tray, rollups, "the Tickets entries don't match the tray");
}
