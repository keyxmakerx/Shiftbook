//! Drafts: typing not saved anywhere yet (rules in `shiftbook_core::drafts`). They stay on this
//! device: a sync leaves them out.

use serde::Serialize;
use shiftbook_core::drafts::check_draft;
use shiftbook_core::ids::OwnerId;
use sqlx::Row;
use uuid::Uuid;

use crate::repo::{now_text, Result};
use crate::SqliteStore;

/// Typing kept for one place.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Draft {
    /// Where it was typed: `box:<name>`, or `entry:`, `ticket:`, `tray:` or `note:` and an id.
    pub place: String,
    /// What to call it when asking about it.
    pub title: String,
    /// What was typed.
    pub body: String,
    /// The saved text it started from, for a record's notepad.
    pub was: Option<String>,
}

impl SqliteStore {
    /// Every draft, oldest first.
    pub async fn drafts(&self, owner: OwnerId) -> Result<Vec<Draft>> {
        let rows = sqlx::query(
            "SELECT place, title, body, was FROM drafts WHERE owner_id = $1 ORDER BY updated_at, id",
        )
        .bind(owner.to_string())
        .fetch_all(&self.pool)
        .await?;
        rows.iter()
            .map(|r| {
                Ok(Draft {
                    place: r.try_get("place")?,
                    title: r.try_get("title")?,
                    body: r.try_get("body")?,
                    was: r.try_get("was")?,
                })
            })
            .collect()
    }

    /// Keep a draft, in place of the one already there. A blank one is removed instead, unless
    /// it empties a record's notepad (`was` is set).
    pub async fn keep_draft(&self, owner: OwnerId, draft: &Draft) -> Result<()> {
        let title = check_draft(&draft.place, &draft.title, &draft.body)?;
        if draft.body.trim().is_empty() && draft.was.is_none() {
            return self.drop_draft(owner, &draft.place).await;
        }
        sqlx::query(
            "INSERT INTO drafts (id, owner_id, place, title, body, was, created_at, updated_at) \
             VALUES ($1, $2, $3, $4, $5, $6, $7, $7) \
             ON CONFLICT (owner_id, place) DO UPDATE SET title = excluded.title, \
             body = excluded.body, was = excluded.was, updated_at = excluded.updated_at",
        )
        .bind(Uuid::now_v7().to_string())
        .bind(owner.to_string())
        .bind(&draft.place)
        .bind(title)
        .bind(&draft.body)
        .bind(draft.was.as_deref())
        .bind(now_text())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Forget a draft: it was saved, cleared or thrown away. Fine when there is none.
    pub async fn drop_draft(&self, owner: OwnerId, place: &str) -> Result<()> {
        sqlx::query("DELETE FROM drafts WHERE owner_id = $1 AND place = $2")
            .bind(owner.to_string())
            .bind(place)
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}
