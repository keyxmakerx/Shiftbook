//! The Archive (round 15): cards put away off the Desk, with everything they hold kept. Only the
//! layout changes; the records stay as they are. Owner-scoped, bound parameters only.
//!
//! The Desk once had hand-made piles, project drawers and folders too (rounds 8 to 24).
//! Migration 27 puts their cards back, and [`put_back_old_layout`] does the same for an older
//! file that is brought in later.

use shiftbook_core::canvas::{clamp_spot, ARCHIVE};
use shiftbook_core::ids::OwnerId;
use sqlx::sqlite::SqliteConnection;
use uuid::Uuid;

use crate::canvas::CardRef;
use crate::repo::{now_text, Result};
use crate::SqliteStore;

/// Take apart the piles and drawers an older backup or sync file brought with it, as migration
/// 27 did for the data already here. Does nothing when there are none.
pub(crate) async fn put_back_old_layout(
    conn: &mut SqliteConnection,
) -> std::result::Result<(), sqlx::Error> {
    sqlx::raw_sql(include_str!("../migrations/0027_piles_and_drawers_go.sql"))
        .execute(&mut *conn)
        .await?;
    Ok(())
}

async fn top_z(conn: &mut SqliteConnection, owner: OwnerId) -> Result<i64> {
    let top: Option<i64> = sqlx::query_scalar(
        "SELECT MAX(z) FROM canvas_cards WHERE owner_id = $1 AND deleted_at IS NULL",
    )
    .bind(owner.to_string())
    .fetch_one(&mut *conn)
    .await?;
    Ok(top.unwrap_or(0).saturating_add(1))
}

/// Make sure a card has a layout row (on top, at `at` when given) and set whether it's in the
/// Archive or on the Desk.
async fn place(
    conn: &mut SqliteConnection,
    owner: OwnerId,
    card: CardRef,
    at: Option<(i32, i32)>,
    archived: bool,
) -> Result<()> {
    let z = top_z(conn, owner).await?;
    let now = now_text();
    let (kind, id) = card;
    let drawer = archived.then_some(ARCHIVE);
    let updated = sqlx::query(
        "UPDATE canvas_cards SET x = COALESCE($1, x), y = COALESCE($2, y), z = $3, \
         drawer = $4, updated_at = $5 \
         WHERE owner_id = $6 AND record_kind = $7 AND record_id = $8 AND deleted_at IS NULL",
    )
    .bind(at.map(|a| i64::from(a.0)))
    .bind(at.map(|a| i64::from(a.1)))
    .bind(z)
    .bind(drawer)
    .bind(&now)
    .bind(owner.to_string())
    .bind(kind.as_str())
    .bind(id.to_string())
    .execute(&mut *conn)
    .await?;
    if updated.rows_affected() == 0 {
        let (x, y) = at.unwrap_or((0, 0));
        sqlx::query(
            "INSERT INTO canvas_cards (id, owner_id, record_kind, record_id, x, y, z, drawer, \
             created_at, updated_at, deleted_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $9, NULL)",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(owner.to_string())
        .bind(kind.as_str())
        .bind(id.to_string())
        .bind(i64::from(x))
        .bind(i64::from(y))
        .bind(z)
        .bind(drawer)
        .bind(&now)
        .execute(&mut *conn)
        .await?;
    }
    Ok(())
}

impl SqliteStore {
    /// Put cards away in the Archive, off the Desk. All or nothing.
    pub async fn archive_cards(&self, owner: OwnerId, cards: &[CardRef]) -> Result<()> {
        let mut tx = self.write_tx().await?;
        for &card in cards {
            place(&mut tx, owner, card, None, true).await?;
        }
        tx.commit().await?;
        Ok(())
    }

    /// Take a card out of the Archive and put it back on the Desk at `at`, or with `None` give up
    /// its spot, so the Desk places it as if it had never been moved (Undo for such a card).
    pub async fn unarchive_card(
        &self,
        owner: OwnerId,
        card: CardRef,
        at: Option<(i32, i32)>,
    ) -> Result<()> {
        let mut tx = self.write_tx().await?;
        place(
            &mut tx,
            owner,
            card,
            at.map(|(x, y)| clamp_spot(x, y)),
            false,
        )
        .await?;
        if at.is_none() {
            sqlx::query(
                "UPDATE canvas_cards SET deleted_at = $1, updated_at = $1 WHERE owner_id = $2 \
                 AND record_kind = $3 AND record_id = $4 AND deleted_at IS NULL",
            )
            .bind(now_text())
            .bind(owner.to_string())
            .bind(card.0.as_str())
            .bind(card.1.to_string())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }
}
