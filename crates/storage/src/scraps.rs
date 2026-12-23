//! Inbox scraps became jots (round 26). A scrap was a line saved from Capture, kept in a table
//! of its own; a jot does the same and is a note like any other. [`scraps_to_jots`] moves the
//! ones already there, on unlock and after a restore or a sync that brings some in. The table
//! stays, empty of live rows, so that older backups and sync files still fit.
//!
//! Everything written here is worked out from the scrap itself (the same id, the same time), so
//! two devices that each move the same scrap end up with the same jot, not two.

use shiftbook_core::canvas::CardKind;
use shiftbook_core::dates::format_timestamp;
use shiftbook_core::ids::OwnerId;
use shiftbook_core::notes::note_title;
use sqlx::sqlite::SqliteConnection;
use sqlx::Row;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

use crate::canvas::pair;
use crate::error::StorageError;
use crate::repo::{parse_ts, parse_uuid, Result};

/// When scraps became jots. A jot from an older scrap counts as changed then, so auto-archive
/// doesn't take it off the Desk at once.
const MOVED: OffsetDateTime = datetime!(2026-12-23 00:00 UTC);

/// The time to write on a row that moves: after its last change, so it wins over the old row
/// when it meets one in a sync.
fn stamp(updated_at: &str) -> Result<String> {
    let at = parse_ts(updated_at)? + Duration::seconds(1);
    Ok(format_timestamp(at.max(MOVED)))
}

/// Make every live scrap a jot with its words, its place on the Desk and on boards, and its
/// links. Does nothing when there are none.
pub(crate) async fn scraps_to_jots(conn: &mut SqliteConnection, owner: OwnerId) -> Result<()> {
    let scraps: Vec<(String, String, String, String)> = sqlx::query_as(
        "SELECT id, text, created_at, updated_at FROM inbox_items \
         WHERE owner_id = $1 AND deleted_at IS NULL",
    )
    .bind(owner.to_string())
    .fetch_all(&mut *conn)
    .await?;
    for (id, text, created_at, updated_at) in scraps {
        let at = stamp(&updated_at)?;
        // Another device may have moved it already: that jot stands, even if removed since.
        sqlx::query(
            "INSERT INTO notes (id, owner_id, kind, title, body, tags, keep, created_at, \
             updated_at, template, ticks) \
             SELECT $1, $2, 'jot', $3, $4, '', FALSE, $5, $6, FALSE, '' \
             WHERE NOT EXISTS (SELECT 1 FROM notes WHERE id = $1)",
        )
        .bind(&id)
        .bind(owner.to_string())
        .bind(note_title("", &text)?)
        .bind(&text)
        .bind(&created_at)
        .bind(&at)
        .execute(&mut *conn)
        .await?;
        sqlx::query("UPDATE inbox_items SET deleted_at = $1, updated_at = $1 WHERE id = $2")
            .bind(&at)
            .bind(&id)
            .execute(&mut *conn)
            .await?;
    }
    move_spots(conn, owner).await?;
    move_links(conn, owner).await
}

/// Where scraps were put, on the Desk and on boards. A jot that has a spot of its own keeps it.
async fn move_spots(conn: &mut SqliteConnection, owner: OwnerId) -> Result<()> {
    for (list, change, drop) in [
        (
            "SELECT id, updated_at FROM canvas_cards \
             WHERE owner_id = $1 AND record_kind = 'inbox' AND deleted_at IS NULL",
            "UPDATE canvas_cards SET record_kind = 'note', updated_at = $1 WHERE id = $2 \
             AND NOT EXISTS (SELECT 1 FROM canvas_cards o WHERE o.owner_id = canvas_cards.owner_id \
             AND o.record_kind = 'note' AND o.record_id = canvas_cards.record_id \
             AND o.deleted_at IS NULL)",
            "UPDATE canvas_cards SET deleted_at = $1, updated_at = $1 \
             WHERE id = $2 AND record_kind = 'inbox'",
        ),
        (
            "SELECT id, updated_at FROM board_cards \
             WHERE owner_id = $1 AND record_kind = 'inbox' AND deleted_at IS NULL",
            "UPDATE board_cards SET record_kind = 'note', updated_at = $1 WHERE id = $2 \
             AND NOT EXISTS (SELECT 1 FROM board_cards o WHERE o.owner_id = board_cards.owner_id \
             AND o.board = board_cards.board AND o.record_kind = 'note' \
             AND o.record_id = board_cards.record_id AND o.deleted_at IS NULL)",
            "UPDATE board_cards SET deleted_at = $1, updated_at = $1 \
             WHERE id = $2 AND record_kind = 'inbox'",
        ),
    ] {
        let rows: Vec<(String, String)> = sqlx::query_as(list)
            .bind(owner.to_string())
            .fetch_all(&mut *conn)
            .await?;
        for (id, updated_at) in rows {
            let at = stamp(&updated_at)?;
            for sql in [change, drop] {
                sqlx::query(sql)
                    .bind(&at)
                    .bind(&id)
                    .execute(&mut *conn)
                    .await?;
            }
        }
    }
    Ok(())
}

/// Lines drawn to scraps, or hidden. A pair is stored in a fixed order that goes by kind, so it
/// is put in order again.
async fn move_links(conn: &mut SqliteConnection, owner: OwnerId) -> Result<()> {
    let rows = sqlx::query(
        "SELECT id, a_kind, a_id, b_kind, b_id, updated_at FROM canvas_links \
         WHERE owner_id = $1 AND deleted_at IS NULL AND (a_kind = 'inbox' OR b_kind = 'inbox')",
    )
    .bind(owner.to_string())
    .fetch_all(&mut *conn)
    .await?;
    for row in &rows {
        let end = |kind: &str, id: &str| -> Result<(CardKind, uuid::Uuid)> {
            let kind: String = row.try_get(kind)?;
            let kind = if kind == "inbox" {
                CardKind::Note
            } else {
                kind.parse()
                    .map_err(|_| StorageError::Corrupt("canvas link"))?
            };
            Ok((kind, parse_uuid(row.try_get(id)?)?))
        };
        let (a, b) = pair(end("a_kind", "a_id")?, end("b_kind", "b_id")?);
        let id: String = row.try_get("id")?;
        let at = stamp(row.try_get("updated_at")?)?;
        let moved = sqlx::query(
            "UPDATE canvas_links SET a_kind = $1, a_id = $2, b_kind = $3, b_id = $4, \
             updated_at = $5 WHERE id = $6 AND NOT EXISTS (SELECT 1 FROM canvas_links o \
             WHERE o.owner_id = canvas_links.owner_id AND o.a_kind = $1 AND o.a_id = $2 \
             AND o.b_kind = $3 AND o.b_id = $4 AND o.deleted_at IS NULL)",
        )
        .bind(a.0.as_str())
        .bind(a.1.to_string())
        .bind(b.0.as_str())
        .bind(b.1.to_string())
        .bind(&at)
        .bind(&id)
        .execute(&mut *conn)
        .await?;
        if moved.rows_affected() == 0 {
            sqlx::query("UPDATE canvas_links SET deleted_at = $1, updated_at = $1 WHERE id = $2")
                .bind(&at)
                .bind(&id)
                .execute(&mut *conn)
                .await?;
        }
    }
    Ok(())
}
