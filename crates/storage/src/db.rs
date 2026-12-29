//! The encrypted database (SQLCipher through sqlx) and its migrations.
//!
//! Every connection runs, in this order (sqlx always puts `key` first):
//! `PRAGMA key = "x'<DEK hex>'"`, `PRAGMA cipher_compatibility = 4`,
//! `PRAGMA foreign_keys = ON`, `PRAGMA cipher_memory_security = ON`.
//! The raw 256-bit DEK is used directly, so SQLCipher's own PBKDF2 is skipped.
//! Never set `cipher_plaintext_header_size` or `temp_store = FILE`; statement
//! logging is off so the key pragma can't reach a log.
//!
//! Known limit: sqlx keeps the pragma text (with the hex key) in the connect
//! options for as long as the pool lives, as an ordinary `String` that is not
//! wiped. The options must never be printed with `{:?}`.

use std::borrow::Cow;
use std::path::{Path, PathBuf};

use sqlx::migrate::{Migration, MigrationType, Migrator};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePool, SqlitePoolOptions};
use sqlx::{ConnectOptions, SqlSafeStr};

use crate::error::StorageError;
use crate::fsutil;
use crate::hex;
use crate::vault::Dek;
use crate::DATABASE_FILE_NAME;

/// Most connections the pool opens. SQLite allows one writer at a time anyway.
const MAX_CONNECTIONS: u32 = 4;

/// The schema migrations, embedded in the binary.
const MIGRATIONS: &[(i64, &str, &str)] = &[
    (
        1,
        "initial schema",
        include_str!("../migrations/0001_initial_schema.sql"),
    ),
    (
        2,
        "alpha: colours, tray, custom fields, tick-offs, inbox",
        include_str!("../migrations/0002_alpha.sql"),
    ),
    (
        3,
        "next up list",
        include_str!("../migrations/0003_next_up.sql"),
    ),
    (4, "notes", include_str!("../migrations/0004_notes.sql")),
    (
        5,
        "saved responses",
        include_str!("../migrations/0005_saved_responses.sql"),
    ),
    (6, "canvas", include_str!("../migrations/0006_canvas.sql")),
    (
        7,
        "canvas areas and links",
        include_str!("../migrations/0007_canvas_areas_links.sql"),
    ),
    (
        8,
        "open tickets, ticket projects, bring up",
        include_str!("../migrations/0008_tickets_open_and_bring_up.sql"),
    ),
    (
        9,
        "meeting series",
        include_str!("../migrations/0009_meeting_series.sql"),
    ),
    (
        10,
        "canvas boxes",
        include_str!("../migrations/0010_canvas_boxes.sql"),
    ),
    (
        11,
        "stacks and drawers",
        include_str!("../migrations/0011_stacks_drawers.sql"),
    ),
    (
        12,
        "board spots",
        include_str!("../migrations/0012_board_spots.sql"),
    ),
    (13, "pins", include_str!("../migrations/0013_pins.sql")),
    (
        14,
        "ticket done",
        include_str!("../migrations/0014_ticket_done.sql"),
    ),
    (15, "items", include_str!("../migrations/0015_items.sql")),
    (16, "lists", include_str!("../migrations/0016_lists.sql")),
    (
        17,
        "meeting length, project and logged day",
        include_str!("../migrations/0017_meeting_log.sql"),
    ),
    (
        18,
        "repeating work",
        include_str!("../migrations/0018_repeating_work.sql"),
    ),
    (
        19,
        "MOP notebook: templates and ticks",
        include_str!("../migrations/0019_mop_notebook.sql"),
    ),
    (
        20,
        "wiki: spaces, places and earlier versions",
        include_str!("../migrations/0020_wiki.sql"),
    ),
    (
        21,
        "MOPs on their change ticket",
        include_str!("../migrations/0021_mop_runs.sql"),
    ),
    (
        22,
        "closing out a MOP run: finish time and what was seen",
        include_str!("../migrations/0022_mop_run_close.sql"),
    ),
    (
        23,
        "snoozed tickets",
        include_str!("../migrations/0023_ticket_snoozes.sql"),
    ),
    (
        24,
        "days off",
        include_str!("../migrations/0024_days_off.sql"),
    ),
    (
        25,
        "a ticket's earlier numbers",
        include_str!("../migrations/0025_old_ticket_numbers.sql"),
    ),
    (
        26,
        "find an entry's tickets by index",
        include_str!("../migrations/0026_ticket_entry_index.sql"),
    ),
    (
        27,
        "hand-made piles and drawers go",
        include_str!("../migrations/0027_piles_and_drawers_go.sql"),
    ),
    (
        28,
        "one day for a ticket to come back",
        include_str!("../migrations/0028_one_day_to_come_back.sql"),
    ),
    (
        29,
        "typing not saved yet",
        include_str!("../migrations/0029_drafts.sql"),
    ),
    (
        30,
        "one MOP for several tickets",
        include_str!("../migrations/0030_mop_tickets.sql"),
    ),
];

fn migrator() -> Migrator {
    Migrator::with_migrations(
        MIGRATIONS
            .iter()
            .map(|(version, description, sql)| {
                Migration::new(
                    *version,
                    Cow::Borrowed(*description),
                    MigrationType::Simple,
                    sql.into_sql_str(),
                    false,
                )
            })
            .collect(),
    )
}

/// Path of the database inside the data folder.
pub fn database_path(dir: &Path) -> PathBuf {
    dir.join(DATABASE_FILE_NAME)
}

/// Connect options for an encrypted database file. The key pragma value is
/// `"x'…'"` (a raw key, not a passphrase).
fn encrypted_options(path: &Path, dek: &Dek) -> SqliteConnectOptions {
    let key_hex = hex::encode_secret(dek.expose());
    let pragma_value = zeroize::Zeroizing::new(format!("\"x'{}'\"", key_hex.as_str()));
    SqliteConnectOptions::new()
        .filename(path)
        .create_if_missing(true)
        .pragma("key", pragma_value.as_str().to_owned())
        .pragma("cipher_compatibility", "4")
        .foreign_keys(true)
        .journal_mode(SqliteJournalMode::Delete)
        .pragma("cipher_memory_security", "ON")
        .disable_statement_logging()
}

/// The schema version this build of Shiftbook brings a data file up to.
pub fn latest_schema() -> i64 {
    MIGRATIONS.last().map_or(0, |(version, _, _)| *version)
}

/// Open (or create) the encrypted database at `path` with `dek`, check the key
/// works, then run migrations. A wrong key gives [`StorageError::CannotOpen`].
pub async fn open_encrypted(path: &Path, dek: &Dek) -> Result<SqlitePool, StorageError> {
    if let Some(dir) = path.parent() {
        fsutil::create_private_dir(dir).map_err(StorageError::Io)?;
    }
    let pool = connect(encrypted_options(path, dek)).await?;
    fsutil::make_file_private(path).map_err(StorageError::Io)?;
    migrate(&pool).await?;
    Ok(pool)
}

/// Open a data file that should already be there, without changing it: a missing file is
/// [`StorageError::Missing`] (never a new, empty one) and nothing is migrated. Follow with
/// [`migrate`] once a backup is safe (see [`needs_upgrade`]).
pub async fn open_existing(path: &Path, dek: &Dek) -> Result<SqlitePool, StorageError> {
    // An empty file is what is left when something cut it off: SQLite would take it for new.
    match std::fs::metadata(path) {
        Ok(meta) if meta.len() > 0 => {}
        Ok(_) => return Err(StorageError::CannotOpen),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(StorageError::Missing),
        Err(e) => return Err(StorageError::Io(e)),
    }
    let pool = connect(encrypted_options(path, dek).create_if_missing(false)).await?;
    fsutil::make_file_private(path).map_err(StorageError::Io)?;
    Ok(pool)
}

/// Connect and read once: the first read of the file is where a wrong key shows up.
async fn connect(options: SqliteConnectOptions) -> Result<SqlitePool, StorageError> {
    let pool = SqlitePoolOptions::new()
        .max_connections(MAX_CONNECTIONS)
        // Once a connection meets a damaged page, SQLCipher fails everything after it too.
        // Drop it, so the parts that can still be read stay open.
        .after_release(|conn, _| {
            Box::pin(async move {
                let ok = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sqlite_master")
                    .fetch_one(conn)
                    .await;
                Ok(ok.is_ok())
            })
        })
        .connect_with(options)
        .await
        .map_err(StorageError::from_open)?;
    #[cfg(test)]
    crate::test_rt::track(&pool);
    if let Err(e) = sqlx::query_scalar::<_, i64>("SELECT count(*) FROM sqlite_master")
        .fetch_one(&pool)
        .await
    {
        pool.close().await;
        return Err(StorageError::from_open(e));
    }
    Ok(pool)
}

/// The version the data file is at: 0 before its first migration.
async fn schema_version(pool: &SqlitePool) -> Result<i64, StorageError> {
    let started: i64 =
        sqlx::query_scalar("SELECT count(*) FROM sqlite_master WHERE name = '_sqlx_migrations'")
            .fetch_one(pool)
            .await?;
    if started == 0 {
        return Ok(0);
    }
    let version: Option<i64> = sqlx::query_scalar("SELECT MAX(version) FROM _sqlx_migrations")
        .fetch_one(pool)
        .await?;
    Ok(version.unwrap_or(0))
}

/// True when [`migrate`] would change a data file that already holds something, so it should
/// be backed up first. A file from a newer version is refused ([`StorageError::TooNew`]).
pub async fn needs_upgrade(pool: &SqlitePool) -> Result<bool, StorageError> {
    let at = schema_version(pool).await?;
    if at > latest_schema() {
        return Err(StorageError::TooNew);
    }
    Ok(at > 0 && at < latest_schema())
}

/// Bring the data file up to this version. Each step is all or nothing.
pub async fn migrate(pool: &SqlitePool) -> Result<(), StorageError> {
    Ok(migrator().run(pool).await?)
}

/// Make a new data file as an earlier version of the app left it, to test upgrades with.
#[doc(hidden)]
pub async fn create_at_schema(
    path: &Path,
    dek: &Dek,
    version: i64,
) -> Result<SqlitePool, StorageError> {
    let pool = connect(encrypted_options(path, dek).create_if_missing(true)).await?;
    migrator().run_to(version, &pool).await?;
    Ok(pool)
}

/// Where a data file that can't be used is moved, next to the new one. Never deleted, except
/// by Delete all data.
pub const SET_ASIDE_PREFIX: &str = "shiftbook-set-aside-";

/// The folder, inside the data folder, where a restore fills a new data file before it takes
/// the old one's place.
pub const RESTORING_FOLDER: &str = "restoring";

/// Remove what a restore into a new file left in `dir`, if anything.
pub fn clear_restoring(dir: &Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(dir.join(RESTORING_FOLDER)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Move the data file (and its unfinished-save file) out of the way, keeping it. Nothing to
/// move is fine. Returns where it went.
pub fn set_aside(dir: &Path, at: time::OffsetDateTime) -> std::io::Result<Option<PathBuf>> {
    let from = database_path(dir);
    if !from.exists() {
        // A leftover journal would be replayed into the next file of this name.
        move_side_files(dir, None)?;
        return Ok(None);
    }
    let stamp = at.unix_timestamp_nanos() / 1_000_000;
    let to = dir.join(format!("{SET_ASIDE_PREFIX}{stamp}.db"));
    move_side_files(dir, Some(&to))?;
    std::fs::rename(&from, &to)?;
    Ok(Some(to))
}

/// Move the journal files beside the data file next to `to`, or remove them.
fn move_side_files(dir: &Path, to: Option<&Path>) -> std::io::Result<()> {
    for suffix in crate::wipe::DATABASE_SIDE_SUFFIXES {
        let from = dir.join(format!("{DATABASE_FILE_NAME}{suffix}"));
        let moved = match to {
            Some(to) => {
                let mut name = to.as_os_str().to_owned();
                name.push(suffix);
                std::fs::rename(&from, name)
            }
            None => std::fs::remove_file(&from),
        };
        match moved {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// Unit-test helper: options for opening a file with no key at all.
#[cfg(test)]
pub(crate) fn plain_options(path: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(path)
        .disable_statement_logging()
}

#[cfg(test)]
pub(crate) fn test_dek(byte: u8) -> Dek {
    Dek::from_bytes_for_tests([byte; 32])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fsutil::test_dir::TestDir;
    use crate::test_rt::block_on;
    use sqlx::{Connection, Row};

    #[test]
    fn database_cannot_be_read_without_the_key() {
        let dir = TestDir::new("db-key");
        let path = database_path(dir.path());
        let dek = test_dek(7);
        block_on(async {
            let pool = open_encrypted(&path, &dek).await.unwrap();
            sqlx::query(
                "INSERT INTO users (id, display_name, created_at, updated_at) \
                 VALUES ($1, $2, $3, $3)",
            )
            .bind("0190f6a0-0000-7000-8000-000000000001")
            .bind("Secret Name")
            .bind("2026-10-15T00:00:00Z")
            .execute(&pool)
            .await
            .unwrap();
            pool.close().await;

            // The file does not start with the plain SQLite header.
            let bytes = std::fs::read(&path).unwrap();
            assert!(bytes.len() >= 4096);
            assert_ne!(&bytes[..16], b"SQLite format 3\0");
            // And the inserted text isn't in it anywhere.
            assert!(!bytes.windows(11).any(|w| w == b"Secret Name"));

            // No key: the first query fails.
            let mut conn = plain_options(&path).connect().await.unwrap();
            let res = sqlx::query("SELECT count(*) FROM sqlite_master")
                .fetch_one(&mut conn)
                .await;
            assert!(res.is_err(), "opened without a key");
            conn.close().await.ok();

            // Wrong key: refused by open_encrypted.
            assert!(matches!(
                open_encrypted(&path, &test_dek(8)).await,
                Err(StorageError::CannotOpen)
            ));

            // Right key: the data is there.
            let pool = open_encrypted(&path, &dek).await.unwrap();
            let name: String = sqlx::query_scalar("SELECT display_name FROM users")
                .fetch_one(&pool)
                .await
                .unwrap();
            assert_eq!(name, "Secret Name");
            pool.close().await;
        });
    }

    #[test]
    fn key_pragma_runs_before_anything_else() {
        // If any statement touched the file before `PRAGMA key`, SQLCipher would
        // treat the file as plain and a later key would be ignored or fail. A
        // brand-new file written through the pool must be encrypted from page 1,
        // and every pooled connection (not just the first) must carry the key.
        let dir = TestDir::new("db-order");
        let path = database_path(dir.path());
        let dek = test_dek(42);
        block_on(async {
            let pool = open_encrypted(&path, &dek).await.unwrap();
            let mut held = Vec::new();
            for _ in 0..MAX_CONNECTIONS {
                let mut conn = pool.acquire().await.unwrap();
                let n: i64 = sqlx::query_scalar("SELECT count(*) FROM settings")
                    .fetch_one(&mut *conn)
                    .await
                    .unwrap();
                assert_eq!(n, 0);
                let row = sqlx::query("PRAGMA cipher_memory_security")
                    .fetch_one(&mut *conn)
                    .await
                    .unwrap();
                let value: String = row.try_get(0).unwrap();
                assert_eq!(value, "1", "cipher_memory_security is on");
                let fk: i64 = sqlx::query_scalar("PRAGMA foreign_keys")
                    .fetch_one(&mut *conn)
                    .await
                    .unwrap();
                assert_eq!(fk, 1);
                held.push(conn);
            }
            let version: String = sqlx::query_scalar("PRAGMA cipher_version")
                .fetch_one(&mut *held[0])
                .await
                .unwrap();
            assert!(version.starts_with('4'), "SQLCipher 4.x, got {version}");
            drop(held);
            pool.close().await;
        });
        let bytes = std::fs::read(&path).unwrap();
        assert_ne!(&bytes[..16], b"SQLite format 3\0");
    }

    #[test]
    fn migrations_are_idempotent() {
        let dir = TestDir::new("db-migrate");
        let path = database_path(dir.path());
        let dek = test_dek(1);
        block_on(async {
            let pool = open_encrypted(&path, &dek).await.unwrap();
            pool.close().await;
            let pool = open_encrypted(&path, &dek).await.unwrap();
            let tables: Vec<String> = sqlx::query_scalar(
                "SELECT name FROM sqlite_master WHERE type = 'table' \
                 AND name NOT LIKE '\\_%' ESCAPE '\\' AND name NOT LIKE 'sqlite%' ORDER BY name",
            )
            .fetch_all(&pool)
            .await
            .unwrap();
            assert_eq!(
                tables,
                [
                    "board_cards",
                    "canvas_areas",
                    "canvas_cards",
                    "canvas_folders",
                    "canvas_labels",
                    "canvas_links",
                    "canvas_stacks",
                    "category_code_defaults",
                    "custom_fields",
                    "custom_values",
                    "days_off",
                    "drafts",
                    "frequencies",
                    "inbox_items",
                    "items",
                    "kind_code_defaults",
                    "list_options",
                    "meeting_series",
                    "mop_runs",
                    "mop_tickets",
                    "next_up_items",
                    "note_versions",
                    "notes",
                    "pins",
                    "projects",
                    "recurring_tasks",
                    "saved_responses",
                    "settings",
                    "task_checklist_items",
                    "tasks",
                    "ticket_snoozes",
                    "ticket_tray",
                    "tickets",
                    "time_entries",
                    "timesheet_codes",
                    "timesheet_ticks",
                    "timesheet_weeks",
                    "users",
                    "wiki_places",
                    "wiki_spaces"
                ]
            );
            // Every table has the common columns.
            for table in &tables {
                let cols: Vec<String> =
                    sqlx::query_scalar("SELECT name FROM pragma_table_info($1)")
                        .bind(table)
                        .fetch_all(&pool)
                        .await
                        .unwrap();
                for common in ["id", "created_at", "updated_at", "deleted_at"] {
                    assert!(cols.iter().any(|c| c == common), "{table}.{common}");
                }
                if table != "users" {
                    assert!(cols.iter().any(|c| c == "owner_id"), "{table}.owner_id");
                }
            }
            pool.close().await;
        });
    }

    /// The Desk looks up each entry's tickets: without the right index SQLite reads every
    /// ticket the owner has, each time.
    #[test]
    fn an_entrys_tickets_are_found_by_index() {
        let dir = TestDir::new("db-ticket-index");
        let path = database_path(dir.path());
        block_on(async {
            let pool = open_encrypted(&path, &test_dek(4)).await.unwrap();
            let plan = sqlx::query(
                "EXPLAIN QUERY PLAN SELECT id FROM tickets WHERE owner_id = $1 \
                 AND time_entry_id = $2 AND deleted_at IS NULL ORDER BY id",
            )
            .bind("owner")
            .bind("entry")
            .fetch_all(&pool)
            .await
            .unwrap();
            let steps: Vec<String> = plan.iter().map(|r| r.get("detail")).collect();
            assert!(
                steps
                    .iter()
                    .any(|s| s.contains("(owner_id=? AND time_entry_id=?)")),
                "{steps:?}"
            );
        });
    }

    #[test]
    fn an_existing_file_is_never_made_up() {
        let dir = TestDir::new("db-existing");
        let path = database_path(dir.path());
        let dek = test_dek(5);
        block_on(async {
            assert!(matches!(
                open_existing(&path, &dek).await,
                Err(StorageError::Missing)
            ));
            assert!(!path.exists(), "looking for it doesn't create it");
            std::fs::write(&path, b"").unwrap();
            assert!(matches!(
                open_existing(&path, &dek).await,
                Err(StorageError::CannotOpen)
            ));
            std::fs::remove_file(&path).unwrap();

            open_encrypted(&path, &dek).await.unwrap().close().await;
            let pool = open_existing(&path, &dek).await.unwrap();
            assert!(!needs_upgrade(&pool).await.unwrap());
            sqlx::query("DELETE FROM _sqlx_migrations WHERE version = $1")
                .bind(latest_schema())
                .execute(&pool)
                .await
                .unwrap();
            assert!(needs_upgrade(&pool).await.unwrap());
            sqlx::query("UPDATE _sqlx_migrations SET version = 9999 WHERE version = 1")
                .execute(&pool)
                .await
                .unwrap();
            assert!(matches!(
                needs_upgrade(&pool).await,
                Err(StorageError::TooNew)
            ));
            pool.close().await;
        });
    }

    #[test]
    fn set_aside_keeps_the_file_and_its_journal() {
        let dir = TestDir::new("db-aside");
        let path = database_path(dir.path());
        std::fs::write(&path, b"old").unwrap();
        std::fs::write(dir.path().join("shiftbook.db-journal"), b"j").unwrap();
        let to = set_aside(dir.path(), time::OffsetDateTime::now_utc())
            .unwrap()
            .unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), b"old");
        let mut journal = to.into_os_string();
        journal.push("-journal");
        assert_eq!(std::fs::read(journal).unwrap(), b"j");
        assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 2);
        // Nothing there: nothing to do.
        assert!(set_aside(dir.path(), time::OffsetDateTime::now_utc())
            .unwrap()
            .is_none());
    }

    #[cfg(unix)]
    #[test]
    fn database_file_is_private() {
        use std::os::unix::fs::PermissionsExt;
        let dir = TestDir::new("db-perms");
        let path = database_path(dir.path());
        block_on(async {
            let pool = open_encrypted(&path, &test_dek(3)).await.unwrap();
            pool.close().await;
        });
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}
