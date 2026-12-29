//! MOPs on their change ticket (see `shiftbook_core::change`): attaching one to a ticket from
//! a template, a wiki page or blank, its status, change window and tick times. Owner-scoped,
//! bound parameters only, soft deletes.

use std::collections::HashMap;

use shiftbook_core::change::{
    join_tick_times, parse_tick_times, run_times, set_seen, tick_times, MopStatus, Seen, TickTimes,
};
use shiftbook_core::dates::{format_date, format_timestamp, parse_date};
use shiftbook_core::ids::{ItemId, NoteId, OwnerId, ProjectId};
use shiftbook_core::model::Note;
use shiftbook_core::mop::{clean_values, fill_blanks, filled_title};
use shiftbook_core::notes::{join_tags, NoteKind};
use shiftbook_core::tray::new_tray_tickets;
use shiftbook_core::CoreError;
use sqlx::sqlite::{SqliteConnection, SqliteRow};
use sqlx::Row;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::error::StorageError;
use crate::items::{item_for_number, newest_day};
use crate::notes::NoteInput;
use crate::repo::{now_text, parse_opt_ts, parse_ts, parse_uuid, Result};
use crate::work::{insert_tray_row, opt_uuid, sync_tray};
use crate::SqliteStore;

/// Latest start of a change window, minutes after midnight.
const LAST_MINUTE: u32 = 24 * 60 - 1;

/// What a new MOP starts from.
#[derive(Debug, Clone)]
pub enum MopFrom {
    /// A MOP template, with what's typed into its blanks (the ticket and title fill
    /// themselves when left out) and an optional title.
    Template {
        /// The template's note id.
        id: NoteId,
        /// Blank name and value pairs.
        values: Vec<(String, String)>,
        /// A title; blank uses the template's, filled in.
        title: String,
    },
    /// A wiki page, copied in so the page stays as it is.
    Page(NoteId),
    /// A file's words, copied in (checked and tidied by `shiftbook_core::mop::import_text`).
    File {
        /// What to call the MOP.
        title: String,
        /// The words.
        body: String,
    },
    /// Nothing yet, with this title.
    Blank(String),
}

/// A MOP on a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MopRun {
    /// The MOP's note id.
    pub mop: Uuid,
    /// Its title.
    pub title: String,
    /// The ticket it's on (the first one, when it covers several).
    pub ticket: String,
    /// The other tickets it covers, in the order they were added.
    pub also: Vec<String>,
    /// The template it was made from, if any.
    pub template: Option<Uuid>,
    /// Where it stands.
    pub status: MopStatus,
    /// The change window's day and start (minutes after midnight), if set.
    pub window: Option<(Date, u32)>,
    /// When each ticked line was ticked.
    pub tick_times: TickTimes,
    /// When this run went Running (cleared when it goes back to Draft or Ready).
    pub started_at: Option<OffsetDateTime>,
    /// When it went Done or Backed out.
    pub finished_at: Option<OffsetDateTime>,
    /// What was seen at each step that has something written.
    pub seen: Seen,
}

/// The stored form of what was seen: a JSON list of `[key, text]` pairs ("" for none).
fn join_seen(seen: &[(String, String)]) -> String {
    if seen.is_empty() {
        return String::new();
    }
    serde_json::to_string(seen).unwrap_or_default()
}

/// Read the stored form back; anything unreadable is nothing.
fn parse_seen(text: &str) -> Seen {
    serde_json::from_str(text).unwrap_or_default()
}

fn run_from_row(row: &SqliteRow) -> Result<MopRun> {
    let status: String = row.try_get("status")?;
    let on: Option<String> = row.try_get("window_on")?;
    let at: Option<i64> = row.try_get("window_at")?;
    let window = match (on, at) {
        (Some(on), Some(at)) => Some((
            parse_date(&on).map_err(|_| StorageError::Corrupt("date"))?,
            u32::try_from(at).unwrap_or(0).min(LAST_MINUTE),
        )),
        _ => None,
    };
    Ok(MopRun {
        mop: parse_uuid(row.try_get("id")?)?,
        title: row.try_get("title")?,
        ticket: row.try_get("number")?,
        also: Vec::new(),
        template: opt_uuid(row.try_get("template_id")?)?,
        status: status
            .parse()
            .map_err(|_| StorageError::Corrupt("MOP status"))?,
        window,
        tick_times: parse_tick_times(&row.try_get::<String, _>("tick_times")?),
        started_at: parse_opt_ts(row.try_get("started_at")?)?,
        finished_at: parse_opt_ts(row.try_get("finished_at")?)?,
        seen: parse_seen(&row.try_get::<String, _>("seen")?),
    })
}

/// One ticket number, as the tray would take it. Blank or more than one: refused.
pub(crate) fn one_ticket(ticket: &str) -> Result<String> {
    match new_tray_tickets::<&str>(&[], ticket)?.as_slice() {
        [one] => Ok(one.clone()),
        _ => Err(CoreError::NotAChoice {
            value: ticket.chars().take(30).collect(),
        }
        .into()),
    }
}

/// A ticket on no day (made just now, or taken off every day) has no card anywhere, so a MOP
/// on it would have nowhere to show: put it on `today`'s Tickets tray. True when it did.
async fn show_ticket(
    tx: &mut SqliteConnection,
    owner: OwnerId,
    item: ItemId,
    number: &str,
    today: Date,
) -> Result<bool> {
    let added = newest_day(&mut *tx, owner, item).await?.is_none();
    if added {
        insert_tray_row(&mut *tx, owner, today, number).await?;
        sync_tray(&mut *tx, owner, today).await?;
    }
    Ok(added)
}

/// Put a MOP on `number`'s ticket, making the ticket if it isn't there. True when the ticket
/// also went on `today`'s tray (see [`show_ticket`]).
async fn put_on_ticket(
    tx: &mut SqliteConnection,
    owner: OwnerId,
    mop: NoteId,
    number: &str,
    template: Option<Uuid>,
    today: Date,
) -> Result<bool> {
    let item = item_for_number(&mut *tx, owner, number).await?;
    let now = now_text();
    sqlx::query(
        "INSERT INTO mop_runs (id, owner_id, item_id, template_id, status, window_on, \
         window_at, tick_times, started_at, created_at, updated_at, deleted_at) \
         VALUES ($1, $2, $3, $4, 'draft', NULL, NULL, '', NULL, $5, $5, NULL) \
         ON CONFLICT (id) DO UPDATE SET item_id = $3, deleted_at = NULL, updated_at = $5",
    )
    .bind(mop.to_string())
    .bind(owner.to_string())
    .bind(item.id.to_string())
    .bind(template.map(|t| t.to_string()))
    .bind(&now)
    .execute(&mut *tx)
    .await?;
    show_ticket(tx, owner, item.id, number, today).await
}

macro_rules! run_select {
    () => {
        "SELECT r.id, n.title, i.number, r.template_id, r.status, r.window_on, \
         r.window_at, r.tick_times, r.started_at, r.finished_at, r.seen FROM mop_runs r \
         JOIN notes n ON n.id = r.id JOIN items i ON i.id = r.item_id \
         WHERE r.owner_id = $1 AND r.deleted_at IS NULL AND n.deleted_at IS NULL"
    };
}

impl SqliteStore {
    /// Make a MOP and attach it to `ticket` (matched ignoring case).
    ///
    /// A ticket that isn't in Shiftbook yet is made and put on `today`'s Tickets tray, so a
    /// MOP can be written before its change has been worked on (like [`Self::link_mop`]).
    pub async fn attach_mop(
        &self,
        owner: OwnerId,
        ticket: &str,
        from: MopFrom,
        today: Date,
    ) -> Result<Note> {
        let item: Option<(String, Option<String>)> = sqlx::query_as(
            "SELECT number, project_id FROM items WHERE owner_id = $1 \
             AND lower(number) = lower($2) AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .bind(ticket.trim())
        .fetch_optional(&self.pool)
        .await?;
        let (number, project) = match item {
            Some((number, project)) => (number, project),
            None => (one_ticket(ticket)?, None),
        };
        let project = opt_uuid(project)?.map(ProjectId::from_uuid);
        let (input, template) = match from {
            MopFrom::Template { id, values, title } => {
                let tpl = self.get_note(owner, id).await?;
                if !(tpl.kind == NoteKind::Mop && tpl.template) {
                    return Err(CoreError::NotAChoice { value: tpl.title }.into());
                }
                let mut values = clean_values(&values)?;
                // The ticket and its title fill themselves unless typed.
                for (name, value) in [
                    ("ticket", number.clone()),
                    ("title", title.trim().to_string()),
                ] {
                    let typed = values
                        .iter()
                        .any(|(n, v)| n.eq_ignore_ascii_case(name) && !v.is_empty());
                    if !typed && !value.is_empty() {
                        values.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
                        values.push((name.to_string(), value));
                    }
                }
                let input = NoteInput {
                    kind: NoteKind::Mop,
                    title: filled_title("", &tpl.title, &values),
                    body: fill_blanks(&tpl.body, &values),
                    project: project.or(tpl.project_id),
                    tags: join_tags(&tpl.tags),
                    template: false,
                };
                (input, Some(*id.as_uuid()))
            }
            MopFrom::Page(id) => {
                let page = self.get_note(owner, id).await?;
                let input = NoteInput {
                    kind: NoteKind::Mop,
                    title: format!("{} · {}", number, page.title),
                    body: page.body,
                    project,
                    tags: String::new(),
                    template: false,
                };
                (input, None)
            }
            MopFrom::File { title, body } => {
                let input = NoteInput {
                    kind: NoteKind::Mop,
                    title,
                    body,
                    project,
                    tags: String::new(),
                    template: false,
                };
                (input, None)
            }
            MopFrom::Blank(title) => {
                let title = if title.trim().is_empty() {
                    format!("MOP for {number}")
                } else {
                    title
                };
                let input = NoteInput {
                    kind: NoteKind::Mop,
                    title,
                    body: String::new(),
                    project,
                    tags: String::new(),
                    template: false,
                };
                (input, None)
            }
        };
        let note = self.create_note(owner, &input).await?;
        let mut tx = self.write_tx().await?;
        put_on_ticket(&mut tx, owner, note.id, &number, template, today).await?;
        tx.commit().await?;
        Ok(note)
    }

    /// Put a MOP written on its own (in Notes, before its ticket existed) on `ticket`. The
    /// ticket is made if it isn't there yet. A MOP already on a ticket: refused. A ticket on
    /// no day goes on `today`'s Tickets tray in the same transaction, and the answer is true.
    pub async fn link_mop(
        &self,
        owner: OwnerId,
        mop: NoteId,
        ticket: &str,
        today: Date,
    ) -> Result<bool> {
        let note = self.get_note(owner, mop).await?;
        if note.kind != NoteKind::Mop || note.template {
            return Err(CoreError::NotAChoice { value: note.title }.into());
        }
        if self.mop_run(owner, mop).await?.is_some() {
            return Err(CoreError::NotAChoice {
                value: "already on a ticket".into(),
            }
            .into());
        }
        let number = one_ticket(ticket)?;
        let mut tx = self.write_tx().await?;
        let added = put_on_ticket(&mut tx, owner, mop, &number, None, today).await?;
        tx.commit().await?;
        Ok(added)
    }

    /// MOPs on tickets, newest first; with `ticket`, only that ticket's (ignoring case).
    pub async fn mop_runs(&self, owner: OwnerId, ticket: Option<&str>) -> Result<Vec<MopRun>> {
        let rows = sqlx::query(concat!(
            run_select!(),
            " AND ($2 IS NULL OR lower(i.number) = lower($2) OR r.id IN \
             (SELECT x.mop_id FROM mop_tickets x JOIN items xi ON xi.id = x.item_id \
             WHERE x.owner_id = $1 AND x.deleted_at IS NULL AND lower(xi.number) = lower($2))) \
             ORDER BY r.created_at DESC, r.id DESC"
        ))
        .bind(owner.to_string())
        .bind(ticket.map(str::trim))
        .fetch_all(&self.pool)
        .await?;
        let mut also = self.mop_other_tickets(owner).await?;
        rows.iter()
            .map(|row| {
                let mut run = run_from_row(row)?;
                run.also = also.remove(&run.mop).unwrap_or_default();
                Ok(run)
            })
            .collect()
    }

    /// One MOP's run (`None` for a note that isn't a MOP on a ticket).
    pub async fn mop_run(&self, owner: OwnerId, mop: NoteId) -> Result<Option<MopRun>> {
        let row = sqlx::query(concat!(run_select!(), " AND r.id = $2"))
            .bind(owner.to_string())
            .bind(mop.to_string())
            .fetch_optional(&self.pool)
            .await?;
        let Some(mut run) = row.as_ref().map(run_from_row).transpose()? else {
            return Ok(None);
        };
        run.also = self
            .mop_other_tickets(owner)
            .await?
            .remove(&run.mop)
            .unwrap_or_default();
        Ok(Some(run))
    }

    /// The tickets each MOP covers besides its main one, in the order they were added.
    async fn mop_other_tickets(&self, owner: OwnerId) -> Result<HashMap<Uuid, Vec<String>>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT x.mop_id, i.number FROM mop_tickets x JOIN items i ON i.id = x.item_id \
             WHERE x.owner_id = $1 AND x.deleted_at IS NULL ORDER BY x.updated_at, x.id",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        let mut out: HashMap<Uuid, Vec<String>> = HashMap::new();
        for (mop, number) in rows {
            out.entry(parse_uuid(&mop)?).or_default().push(number);
        }
        Ok(out)
    }

    /// Put a MOP that is already on a ticket on more tickets too (one number or several, as
    /// typed). It stays one MOP with one run. Tickets it already covers are left alone. True
    /// when any of them was on no day and went on `today`'s Tickets tray.
    pub async fn add_mop_tickets(
        &self,
        owner: OwnerId,
        mop: NoteId,
        tickets: &str,
        today: Date,
    ) -> Result<bool> {
        let run = self
            .mop_run(owner, mop)
            .await?
            .ok_or(StorageError::NotFound)?;
        let has: Vec<String> = std::iter::once(run.ticket).chain(run.also).collect();
        let mut tx = self.write_tx().await?;
        let mut added = false;
        for number in new_tray_tickets(&has, tickets)? {
            let item = item_for_number(&mut tx, owner, &number).await?;
            let now = now_text();
            sqlx::query(
                "INSERT INTO mop_tickets (id, owner_id, mop_id, item_id, created_at, updated_at, \
                 deleted_at) VALUES ($1, $2, $3, $4, $5, $5, NULL) \
                 ON CONFLICT (mop_id, item_id) DO UPDATE SET deleted_at = NULL, updated_at = $5",
            )
            .bind(Uuid::now_v7().to_string())
            .bind(owner.to_string())
            .bind(mop.to_string())
            .bind(item.id.to_string())
            .bind(&now)
            .execute(&mut *tx)
            .await?;
            added |= show_ticket(&mut tx, owner, item.id, &number, today).await?;
        }
        tx.commit().await?;
        Ok(added)
    }

    /// Take a MOP off one of the other tickets it covers. Its main ticket stays.
    pub async fn drop_mop_ticket(&self, owner: OwnerId, mop: NoteId, ticket: &str) -> Result<()> {
        let done = sqlx::query(
            "UPDATE mop_tickets SET deleted_at = $1, updated_at = $1 WHERE owner_id = $2 \
             AND mop_id = $3 AND deleted_at IS NULL AND item_id IN \
             (SELECT id FROM items WHERE owner_id = $2 AND lower(number) = lower($4))",
        )
        .bind(now_text())
        .bind(owner.to_string())
        .bind(mop.to_string())
        .bind(ticket.trim())
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }

    /// Set where a MOP stands. Its start and finish follow
    /// `shiftbook_core::change::run_times`: Running starts the clock, Done or Backed out
    /// stops it, and going back to Draft or Ready clears both.
    pub async fn set_mop_status(
        &self,
        owner: OwnerId,
        mop: NoteId,
        status: MopStatus,
    ) -> Result<()> {
        let mut tx = self.write_tx().await?;
        let row: Option<(Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT started_at, finished_at FROM mop_runs \
             WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL",
        )
        .bind(mop.to_string())
        .bind(owner.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let (started, finished) = row.ok_or(StorageError::NotFound)?;
        let now = now_text();
        let (started, finished) = run_times(
            status,
            parse_opt_ts(started)?,
            parse_opt_ts(finished)?,
            parse_ts(&now)?,
        );
        sqlx::query(
            "UPDATE mop_runs SET status = $1, updated_at = $2, started_at = $3, \
             finished_at = $4 WHERE id = $5 AND owner_id = $6 AND deleted_at IS NULL",
        )
        .bind(status.as_str())
        .bind(&now)
        .bind(started.map(format_timestamp))
        .bind(finished.map(format_timestamp))
        .bind(mop.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Write what was seen at one step of a MOP's run (blank takes it away), for the run
    /// log. `key` is the step's tick key.
    pub async fn set_mop_seen(
        &self,
        owner: OwnerId,
        mop: NoteId,
        key: &str,
        text: &str,
    ) -> Result<()> {
        let mut tx = self.write_tx().await?;
        let before: Option<String> = sqlx::query_scalar(
            "SELECT seen FROM mop_runs WHERE id = $1 AND owner_id = $2 AND deleted_at IS NULL",
        )
        .bind(mop.to_string())
        .bind(owner.to_string())
        .fetch_optional(&mut *tx)
        .await?;
        let before = parse_seen(&before.ok_or(StorageError::NotFound)?);
        let seen = set_seen(&before, key, text)?;
        sqlx::query(
            "UPDATE mop_runs SET seen = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
        )
        .bind(join_seen(&seen))
        .bind(now_text())
        .bind(mop.to_string())
        .bind(owner.to_string())
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    /// Set (or clear, with `None`) a MOP's change window: its day and start.
    pub async fn set_mop_window(
        &self,
        owner: OwnerId,
        mop: NoteId,
        window: Option<(Date, u32)>,
    ) -> Result<()> {
        if window.is_some_and(|(_, at)| at > LAST_MINUTE) {
            return Err(CoreError::SettingInvalid {
                value: "time".into(),
            }
            .into());
        }
        let done = sqlx::query(
            "UPDATE mop_runs SET window_on = $1, window_at = $2, updated_at = $3 \
             WHERE id = $4 AND owner_id = $5 AND deleted_at IS NULL",
        )
        .bind(window.map(|(on, _)| format_date(on)))
        .bind(window.map(|(_, at)| i64::from(at)))
        .bind(now_text())
        .bind(mop.to_string())
        .bind(owner.to_string())
        .execute(&self.pool)
        .await?;
        if done.rows_affected() == 0 {
            return Err(StorageError::NotFound);
        }
        Ok(())
    }

    /// Tick a MOP's lines off (like Checklist mode), keeping when each line was ticked.
    pub async fn tick_mop(&self, owner: OwnerId, mop: NoteId, ticks: &[String]) -> Result<Note> {
        let run = self
            .mop_run(owner, mop)
            .await?
            .ok_or(StorageError::NotFound)?;
        let note = self.set_note_ticks(owner, mop, ticks).await?;
        let now = parse_ts(&now_text())?;
        let times = tick_times(&run.tick_times, &note.ticks, now);
        sqlx::query(
            "UPDATE mop_runs SET tick_times = $1, updated_at = $2 WHERE id = $3 AND owner_id = $4",
        )
        .bind(join_tick_times(&times))
        .bind(now_text())
        .bind(mop.to_string())
        .bind(owner.to_string())
        .execute(&self.pool)
        .await?;
        Ok(note)
    }

    /// When each template was last used for a MOP.
    pub async fn templates_last_used(
        &self,
        owner: OwnerId,
    ) -> Result<HashMap<Uuid, OffsetDateTime>> {
        let rows: Vec<(String, String)> = sqlx::query_as(
            "SELECT template_id, MAX(created_at) FROM mop_runs WHERE owner_id = $1 \
             AND template_id IS NOT NULL AND deleted_at IS NULL GROUP BY template_id",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|(id, at)| Ok((parse_uuid(id)?, parse_ts(at)?)))
            .collect()
    }
}
