//! "Come back on…" (round 25): the one day a thing comes back. A still-open ticket keeps its
//! day by ticket number, in `ticket_snoozes`, however many days and entries it is on: until
//! then it waits out of "Still open from before", and from then on it is brought up. Entries
//! and notes keep theirs in `next_up_items` (or as a pin's chase day), and so does a ticket
//! that was already done when its day was set. Rules are in `shiftbook_core::tray`.

use shiftbook_core::canvas::CardKind;
use shiftbook_core::dates::format_date;
use shiftbook_core::ids::{NextUpItemId, OwnerId};
use shiftbook_core::model::NextUpItem;
use shiftbook_core::nextup::bring_up_text;
use shiftbook_core::tray::{check_snooze, comes_back, one_come_back_day, Snooze};
use sqlx::sqlite::SqliteConnection;
use sqlx::Row;
use time::{Date, OffsetDateTime};
use uuid::Uuid;

use crate::error::StorageError;
use crate::repo::{now_text, parse_ts, parse_uuid, Result};
use crate::work::corrupt_date;
use crate::SqliteStore;

/// A still-open ticket with a day to come back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketDay {
    /// The row's id.
    pub id: Uuid,
    /// The ticket number, as its item has it.
    pub ticket: String,
    /// When the day was set, and the day.
    pub day: Snooze,
    /// The cards it is on (tray rows and the user's entries), latest first; never empty.
    pub cards: Vec<(CardKind, Uuid)>,
    /// The first line of its notepad, if any.
    pub about: Option<String>,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
}

impl TicketDay {
    /// The ticket as a thing brought up on its day, like a card's.
    pub(crate) fn as_next_up(&self, owner: OwnerId) -> Result<NextUpItem> {
        let text = match &self.about {
            Some(line) => bring_up_text(&format!("{} · {line}", self.ticket))?,
            None => self.ticket.clone(),
        };
        Ok(NextUpItem {
            id: NextUpItemId::from_uuid(self.id),
            owner_id: owner,
            position: 0,
            text,
            show_from: Some(self.day.until),
            about: self.cards.first().copied(),
            ticket: Some(self.ticket.clone()),
            done_at: None,
            created_at: self.created_at,
            updated_at: self.updated_at,
            deleted_at: None,
        })
    }
}

/// Every live row, by ticket number.
pub(crate) async fn ticket_snoozes(
    conn: &mut SqliteConnection,
    owner: OwnerId,
) -> Result<Vec<(String, Snooze)>> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT ticket_number, snoozed_on, wake_on FROM ticket_snoozes WHERE owner_id = $1 \
         AND deleted_at IS NULL",
    )
    .bind(owner.to_string())
    .fetch_all(&mut *conn)
    .await?;
    rows.into_iter()
        .map(|(ticket, on, until)| {
            Ok((
                ticket,
                Snooze {
                    on: corrupt_date(&on)?,
                    until: corrupt_date(&until)?,
                },
            ))
        })
        .collect()
}

/// The still-open tickets with a day to come back that hasn't been dealt with
/// (`shiftbook_core::tray::comes_back`), earliest day first.
async fn ticket_days(conn: &mut SqliteConnection, owner: OwnerId) -> Result<Vec<TicketDay>> {
    let rows = sqlx::query(
        "SELECT s.id, i.number, s.snoozed_on, s.wake_on, s.created_at, s.updated_at, i.note, \
         'tray' AS kind, t.id AS card, t.date AS worked, t.created_at AS made \
         FROM ticket_snoozes s \
         JOIN items i ON i.owner_id = s.owner_id AND lower(i.number) = lower(s.ticket_number) \
         AND i.number IS NOT NULL AND i.deleted_at IS NULL \
         JOIN ticket_tray t ON t.item_id = i.id AND t.deleted_at IS NULL \
         WHERE s.owner_id = $1 AND s.deleted_at IS NULL AND i.done = FALSE \
         UNION ALL \
         SELECT s.id, i.number, s.snoozed_on, s.wake_on, s.created_at, s.updated_at, i.note, \
         'entry' AS kind, e.id AS card, e.date AS worked, t.created_at AS made \
         FROM ticket_snoozes s \
         JOIN items i ON i.owner_id = s.owner_id AND lower(i.number) = lower(s.ticket_number) \
         AND i.number IS NOT NULL AND i.deleted_at IS NULL \
         JOIN tickets t ON t.item_id = i.id AND t.deleted_at IS NULL \
         JOIN time_entries e ON e.id = t.time_entry_id AND e.deleted_at IS NULL \
         AND e.source IS NULL \
         WHERE s.owner_id = $1 AND s.deleted_at IS NULL AND i.done = FALSE \
         ORDER BY worked DESC, kind DESC, made DESC, card DESC",
    )
    .bind(owner.to_string())
    .fetch_all(&mut *conn)
    .await?;
    let mut out: Vec<(TicketDay, Date)> = Vec::new();
    for row in &rows {
        let id = parse_uuid(row.try_get("id")?)?;
        let kind: CardKind = row
            .try_get::<String, _>("kind")?
            .parse()
            .map_err(|_| StorageError::Corrupt("card kind"))?;
        let card = (kind, parse_uuid(row.try_get("card")?)?);
        if let Some((day, _)) = out.iter_mut().find(|(d, _)| d.id == id) {
            day.cards.push(card);
            continue;
        }
        out.push((
            TicketDay {
                id,
                ticket: row.try_get("number")?,
                day: Snooze {
                    on: corrupt_date(row.try_get("snoozed_on")?)?,
                    until: corrupt_date(row.try_get("wake_on")?)?,
                },
                cards: vec![card],
                about: row
                    .try_get::<Option<String>, _>("note")?
                    .and_then(|n| n.lines().next().map(|l| l.trim().to_string()))
                    .filter(|l| !l.is_empty()),
                created_at: parse_ts(row.try_get("created_at")?)?,
                updated_at: parse_ts(row.try_get("updated_at")?)?,
            },
            // The rows come latest first, so this is the day it was last worked on.
            corrupt_date(row.try_get("worked")?)?,
        ));
    }
    let mut out: Vec<TicketDay> = out
        .into_iter()
        .filter(|(d, worked)| comes_back(d.day, *worked))
        .map(|(d, _)| d)
        .collect();
    out.sort_by_key(|d| (d.day.until, d.created_at));
    Ok(out)
}

/// Set a ticket's day, or take it away. The follow-up days its tray cards had on their own
/// give way to it.
async fn set_ticket_day(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    ticket: &str,
    day: Option<Snooze>,
) -> Result<()> {
    let now = now_text();
    sqlx::query(
        "UPDATE ticket_snoozes SET deleted_at = $1, updated_at = $1 WHERE owner_id = $2 \
         AND lower(ticket_number) = lower($3) AND deleted_at IS NULL",
    )
    .bind(&now)
    .bind(owner.to_string())
    .bind(ticket)
    .execute(&mut *conn)
    .await?;
    for sql in [
        "UPDATE next_up_items SET deleted_at = $1, updated_at = $1 WHERE owner_id = $2 \
         AND show_from IS NOT NULL AND done_at IS NULL AND deleted_at IS NULL \
         AND about_kind = 'tray' AND about_id IN (SELECT id FROM ticket_tray \
         WHERE owner_id = $2 AND lower(ticket_number) = lower($3))",
        "UPDATE pins SET chase_on = NULL, updated_at = $1 WHERE owner_id = $2 \
         AND chase_on IS NOT NULL AND record_kind = 'tray' AND record_id IN \
         (SELECT id FROM ticket_tray WHERE owner_id = $2 AND lower(ticket_number) = lower($3))",
    ] {
        sqlx::query(sql)
            .bind(&now)
            .bind(owner.to_string())
            .bind(ticket)
            .execute(&mut *conn)
            .await?;
    }
    if let Some(s) = day {
        sqlx::query(
            "INSERT INTO ticket_snoozes (id, owner_id, ticket_number, snoozed_on, wake_on, \
             created_at, updated_at, deleted_at) VALUES ($1, $2, $3, $4, $5, $6, $6, NULL)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(owner.to_string())
        .bind(ticket)
        .bind(format_date(s.on))
        .bind(format_date(s.until))
        .bind(&now)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

/// Give each still-open ticket its one day: follow-up days that were kept on its tray cards or
/// their pins (before round 25, or from an older backup or sync file) move to the ticket. With
/// several, `shiftbook_core::tray::one_come_back_day` picks. Does nothing when there are none.
pub(crate) async fn join_ticket_days(conn: &mut SqliteConnection, owner: OwnerId) -> Result<()> {
    let rows: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT i.number, n.show_from, n.created_at FROM next_up_items n \
         JOIN ticket_tray t ON t.id = n.about_id AND t.deleted_at IS NULL \
         JOIN items i ON i.id = t.item_id AND i.done = FALSE AND i.deleted_at IS NULL \
         WHERE n.owner_id = $1 AND n.about_kind = 'tray' AND n.show_from IS NOT NULL \
         AND n.done_at IS NULL AND n.deleted_at IS NULL AND i.number IS NOT NULL \
         UNION ALL \
         SELECT i.number, p.chase_on, p.updated_at FROM pins p \
         JOIN ticket_tray t ON t.id = p.record_id AND t.deleted_at IS NULL \
         JOIN items i ON i.id = t.item_id AND i.done = FALSE AND i.deleted_at IS NULL \
         WHERE p.owner_id = $1 AND p.record_kind = 'tray' AND p.chase_on IS NOT NULL \
         AND p.deleted_at IS NULL AND i.number IS NOT NULL",
    )
    .bind(owner.to_string())
    .fetch_all(&mut *conn)
    .await?;
    if rows.is_empty() {
        return Ok(());
    }
    let mut found: Vec<(String, Vec<Snooze>)> = Vec::new();
    for (ticket, until, made) in rows {
        let until = corrupt_date(&until)?;
        let day = Snooze {
            on: parse_ts(&made)?.date().min(until),
            until,
        };
        match found
            .iter_mut()
            .find(|(t, _)| t.eq_ignore_ascii_case(&ticket))
        {
            Some((_, days)) => days.push(day),
            None => found.push((ticket, vec![day])),
        }
    }
    let had = ticket_snoozes(conn, owner).await?;
    let today = OffsetDateTime::now_utc().date();
    for (ticket, mut days) in found {
        days.extend(
            had.iter()
                .filter(|(t, _)| t.eq_ignore_ascii_case(&ticket))
                .map(|(_, s)| *s),
        );
        set_ticket_day(conn, owner, &ticket, one_come_back_day(&days, today)).await?;
    }
    Ok(())
}

impl SqliteStore {
    /// The still-open tickets with a day to come back that hasn't been dealt with, earliest
    /// day first.
    pub async fn ticket_days(&self, owner: OwnerId) -> Result<Vec<TicketDay>> {
        let mut conn = self.pool.acquire().await?;
        ticket_days(&mut conn, owner).await
    }

    /// Have a still-open ticket come back on `until`, set on `on`: until then it stays out of
    /// "Still open from before", and from then on it is brought up. `None` takes the day away,
    /// so it is back in the list now. One day per ticket: a new one replaces the old.
    pub async fn snooze_ticket(
        &self,
        owner: OwnerId,
        ticket: &str,
        on: Date,
        until: Option<Date>,
    ) -> Result<()> {
        let day = until.map(|u| check_snooze(on, u)).transpose()?;
        let mut tx = self.write_tx().await?;
        set_ticket_day(&mut tx, owner, ticket.trim(), day).await?;
        tx.commit().await?;
        Ok(())
    }

    /// The number of the still-open ticket a tray card is for; `None` when it is done or gone.
    pub async fn open_ticket_of(&self, owner: OwnerId, tray: Uuid) -> Result<Option<String>> {
        Ok(sqlx::query_scalar(
            "SELECT ticket_number FROM ticket_tray WHERE owner_id = $1 AND id = $2 \
             AND done = FALSE AND deleted_at IS NULL",
        )
        .bind(owner.to_string())
        .bind(tray.to_string())
        .fetch_optional(&self.pool)
        .await?)
    }

    /// Tick off a ticket that came back (its day goes), or put its day back.
    pub(crate) async fn tick_ticket_day(
        &self,
        owner: OwnerId,
        id: NextUpItemId,
        done: bool,
    ) -> Result<bool> {
        let now = now_text();
        let changed = sqlx::query(
            "UPDATE ticket_snoozes SET deleted_at = $1, updated_at = $2 \
             WHERE id = $3 AND owner_id = $4",
        )
        .bind(done.then_some(now.as_str()))
        .bind(&now)
        .bind(id.to_string())
        .bind(owner.to_string())
        .execute(&self.pool)
        .await?;
        Ok(changed.rows_affected() > 0)
    }
}
