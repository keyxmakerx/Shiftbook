//! Errors from the database and repositories. Messages are plain words; the
//! underlying sqlx error is kept as the `source` for debugging but never shown.

use std::io;

use shiftbook_core::CoreError;
use thiserror::Error;

/// Something went wrong reading or writing the database.
#[derive(Debug, Error)]
pub enum StorageError {
    /// Wrong key, or the file is not a Shiftbook database.
    #[error("The data file couldn't be opened.")]
    CannotOpen,
    /// The data file isn't where it should be.
    #[error("The data file is missing.")]
    Missing,
    /// A newer version of Shiftbook has already changed the data file.
    #[error("The data file was changed by a newer version of Shiftbook.")]
    TooNew,
    /// A database operation failed.
    #[error("The data file couldn't be read or saved.")]
    Database(#[source] sqlx::Error),
    /// The schema couldn't be brought up to date.
    #[error("The data file couldn't be updated for this version of Shiftbook.")]
    Migrate(#[source] sqlx::migrate::MigrateError),
    /// The data folder couldn't be created or secured.
    #[error("The data folder couldn't be prepared.")]
    Io(#[source] io::Error),
    /// The input broke a rule from core validation.
    #[error("{0}")]
    Invalid(#[from] CoreError),
    /// "Done" and "Blocked" drive the alert rules and can't be renamed or hidden.
    #[error("\"{0}\" is used by the alerts, so it can't be renamed or hidden.")]
    Protected(String),
    /// The value is already in the list (ignoring case).
    #[error("\"{0}\" is already in this list.")]
    Duplicate(String),
    /// The tray's roll-up entry gets its time and tickets from the tray.
    #[error("This entry's time and tickets come from the Tickets tray.")]
    TrayManaged,
    /// The text was changed somewhere else since the screen showed it, so nothing was saved.
    #[error("This was changed somewhere else since you opened it.")]
    TextChanged,
    /// The record doesn't exist (or belongs to someone else).
    #[error("That item no longer exists.")]
    NotFound,
    /// A stored value couldn't be read back.
    #[error("Some saved data couldn't be read ({0}).")]
    Corrupt(&'static str),
}

/// SQLite's result codes for a damaged file and for a file that isn't a database (which is
/// also what a wrong key or a damaged first page looks like through SQLCipher).
const SQLITE_CORRUPT: i32 = 11;
const SQLITE_NOTADB: i32 = 26;

/// True when the error says the data file itself is damaged (or the key is wrong), rather than
/// busy, full or not allowed.
fn file_unreadable(e: &sqlx::Error) -> bool {
    let sqlx::Error::Database(e) = e else {
        return false;
    };
    // Extended codes keep the plain code in the low byte.
    e.code()
        .and_then(|c| c.parse::<i32>().ok())
        .is_some_and(|c| matches!(c & 0xff, SQLITE_CORRUPT | SQLITE_NOTADB))
}

impl StorageError {
    /// True when the data file is damaged, so only a backup can bring the data back.
    pub fn is_damage(&self) -> bool {
        match self {
            StorageError::CannotOpen | StorageError::Corrupt(_) => true,
            StorageError::Database(e) => file_unreadable(e),
            StorageError::Migrate(
                sqlx::migrate::MigrateError::Execute(e)
                | sqlx::migrate::MigrateError::ExecuteMigration(e, _),
            ) => file_unreadable(e),
            _ => false,
        }
    }

    /// An error from opening the file: damage (or a wrong key) is [`StorageError::CannotOpen`].
    pub(crate) fn from_open(e: sqlx::Error) -> Self {
        if file_unreadable(&e) {
            StorageError::CannotOpen
        } else {
            StorageError::Database(e)
        }
    }
}

impl From<sqlx::Error> for StorageError {
    fn from(e: sqlx::Error) -> Self {
        StorageError::Database(e)
    }
}

impl From<sqlx::migrate::MigrateError> for StorageError {
    fn from(e: sqlx::migrate::MigrateError) -> Self {
        StorageError::Migrate(e)
    }
}
