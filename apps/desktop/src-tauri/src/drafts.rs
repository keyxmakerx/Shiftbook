//! Drafts commands: typing not saved anywhere yet (rules in `shiftbook_core::drafts`).

use shiftbook_storage::drafts::Draft;
use tauri::State;

use crate::session::{CommandError, VaultSession};

type Res<T> = Result<T, CommandError>;

/// Maps to `DataApi.drafts()`.
#[tauri::command]
pub async fn drafts(s: State<'_, VaultSession>) -> Res<Vec<Draft>> {
    let (store, owner) = s.data().await?;
    Ok(store.drafts(owner).await?)
}

/// Maps to `DataApi.keepDraft()`.
#[tauri::command]
pub async fn keep_draft(
    s: State<'_, VaultSession>,
    place: String,
    title: String,
    body: String,
    was: Option<String>,
) -> Res<()> {
    let (store, owner) = s.data().await?;
    let draft = Draft {
        place,
        title,
        body,
        was,
    };
    Ok(store.keep_draft(owner, &draft).await?)
}

/// Maps to `DataApi.dropDraft()`.
#[tauri::command]
pub async fn drop_draft(s: State<'_, VaultSession>, place: String) -> Res<()> {
    let (store, owner) = s.data().await?;
    Ok(store.drop_draft(owner, &place).await?)
}
