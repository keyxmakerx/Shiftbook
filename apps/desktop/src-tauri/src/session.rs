//! The vault session behind the vault commands, kept free of Tauri so it can be
//! unit-tested. One lock guards everything: while an unlock (or its back-off
//! delay) runs, other vault commands answer `busy` instead of queueing.
//!
//! Secrets arrive as `String` from IPC; they are moved into wiped buffers at once
//! and never logged, returned or stored. The only secret that goes back to the
//! WebView is the recovery key, once, right after setup.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use serde::Serialize;
use shiftbook_core::ids::OwnerId;
use shiftbook_core::quickunlock::{valid_pin, window_open, PIN_TRIES};
use shiftbook_core::CoreError;
use shiftbook_storage::backup::{
    self, backups_dir, BackupError, BackupFile, BackupKey, BackupKind, BackupSummary,
};
use shiftbook_storage::db::{self, database_path, open_encrypted};
use shiftbook_storage::repo::SettingsRepository;
use shiftbook_storage::sync;
use shiftbook_storage::{
    create_private_dir, delete_local_data, ExposeSecret, PinWrap, SecretString, SqliteStore,
    StorageError, Vault, VaultDir, VaultError,
};
use time::Date;
use tokio::sync::Mutex;
use zeroize::Zeroizing;

use crate::backoff::Backoff;

/// Name given to the single local user at setup.
const LOCAL_USER_NAME: &str = "Me";
/// Settings key recording when the user confirmed saving the recovery key.
pub const RECOVERY_SAVED_KEY: &str = "security.recovery_key_saved_at";

/// What the unlock screen should show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum VaultStatus {
    /// First run: no vault yet.
    NeedsSetup,
    /// Set up, waiting for the password or recovery key.
    Locked,
    /// Open.
    Unlocked,
}

/// Errors as they cross IPC: short generic codes, never details.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "snake_case")]
pub enum CommandError {
    /// The input broke a rule (empty name, bad colour, too long...).
    InvalidInput,
    /// The text is longer than can be saved.
    TooLong,
    /// The text was changed somewhere else since the screen showed it; nothing was saved.
    TextChanged,
    /// The record doesn't exist (or belongs to someone else).
    NotFound,
    /// The name is already used.
    Duplicate,
    /// The tray's roll-up entry gets its time and tickets from the tray.
    TrayManaged,
    /// Setting a new password without the old one is only allowed straight
    /// after a recovery-key unlock.
    NotAllowed,
    /// Wrong password or recovery key, or the key file was damaged.
    UnlockFailed,
    /// The new password breaks the rules (too short or too long).
    WeakPassword,
    /// Another vault command is still running.
    Busy,
    /// Setup was already done.
    AlreadySetUp,
    /// Unlock before setup.
    NotSetUp,
    /// The command needs the app to be unlocked.
    Locked,
    /// Not a Shiftbook backup, or damaged.
    BackupInvalid,
    /// The backup was made with another key: ask for that password or recovery key.
    BackupNeedsSecret,
    /// The backup was made by a newer version of Shiftbook.
    BackupTooNew,
    /// Fingerprint unlock was cancelled, didn't match, or no longer works (phone).
    FingerprintFailed,
    /// A sync file from a copy of Shiftbook that wasn't set up from this one.
    SyncNotPaired,
    /// The password was right, but the data file is damaged: offer the backups.
    DataDamaged,
    /// The password was right, but the data file is gone: offer the backups.
    DataMissing,
    /// The data file was changed by a newer version of Shiftbook.
    DataTooNew,
    /// The backup made before an upgrade couldn't be saved, so nothing was upgraded.
    UpgradeNotSafe,
    /// Anything else (disk, database, randomness). Details stay in the app.
    StorageError,
}

impl From<BackupError> for CommandError {
    fn from(e: BackupError) -> Self {
        match e {
            BackupError::Invalid => CommandError::BackupInvalid,
            BackupError::NeedsSecret => CommandError::BackupNeedsSecret,
            BackupError::UnlockFailed => CommandError::UnlockFailed,
            BackupError::TooNew => CommandError::BackupTooNew,
            BackupError::Storage(e) => e.into(),
            BackupError::NotPaired => CommandError::SyncNotPaired,
            BackupError::Io(_) | BackupError::Vault => CommandError::StorageError,
        }
    }
}

impl From<VaultError> for CommandError {
    fn from(e: VaultError) -> Self {
        match e {
            VaultError::UnlockFailed => CommandError::UnlockFailed,
            VaultError::WeakPassword(_) => CommandError::WeakPassword,
            VaultError::AlreadySetUp => CommandError::AlreadySetUp,
            VaultError::NotSetUp => CommandError::NotSetUp,
            VaultError::Io(_) | VaultError::Random | VaultError::Kdf => CommandError::StorageError,
        }
    }
}

impl From<StorageError> for CommandError {
    fn from(e: StorageError) -> Self {
        match e {
            StorageError::Invalid(CoreError::TooLong { .. }) => CommandError::TooLong,
            StorageError::Invalid(_) | StorageError::Protected(_) => CommandError::InvalidInput,
            StorageError::TextChanged => CommandError::TextChanged,
            StorageError::Duplicate(_) => CommandError::Duplicate,
            StorageError::NotFound => CommandError::NotFound,
            StorageError::TrayManaged => CommandError::TrayManaged,
            StorageError::Missing => CommandError::DataMissing,
            StorageError::TooNew => CommandError::DataTooNew,
            _ => CommandError::StorageError,
        }
    }
}

/// Which secret `unlock` was given.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    /// The master password.
    Password,
    /// The recovery key.
    RecoveryKey,
}

impl SecretKind {
    fn for_backup(self) -> shiftbook_storage::vault::SecretKind {
        match self {
            SecretKind::Password => shiftbook_storage::vault::SecretKind::Password,
            SecretKind::RecoveryKey => shiftbook_storage::vault::SecretKind::RecoveryKey,
        }
    }

    /// Parse the `kind` argument from the frontend.
    pub fn parse(kind: &str) -> Option<Self> {
        match kind {
            "password" => Some(SecretKind::Password),
            "recovery_key" => Some(SecretKind::RecoveryKey),
            _ => None,
        }
    }
}

/// An open session: the database and the key that opened it. Dropping it wipes
/// the key (`Vault` zeroizes on drop).
struct Session {
    store: SqliteStore,
    owner: OwnerId,
    vault: Arc<Vault>,
    /// Unlocked with the recovery key and no new password set yet.
    needs_new_password: bool,
}

/// When the last full unlock (password, recovery key or setup) happened, by the app's own
/// clock and by the computer's. Quick unlock's window starts here.
#[derive(Clone, Copy)]
struct FullUnlock {
    app: Instant,
    wall: SystemTime,
}

impl FullUnlock {
    fn now() -> Self {
        Self {
            app: Instant::now(),
            wall: SystemTime::now(),
        }
    }

    /// Seconds since, by the app's clock and by the wall clock.
    fn elapsed(self) -> (u64, u64) {
        let wall = SystemTime::now()
            .duration_since(self.wall)
            .map_or(u64::MAX, |d| d.as_secs());
        (self.app.elapsed().as_secs(), wall)
    }
}

/// Quick unlock's PIN window (SECURITY.md "Quick unlock with a PIN"): the DEK wrapped under
/// the PIN, in memory only (wiped on drop), and the wrong PINs left.
struct PinWindow {
    wrap: PinWrap,
    since: FullUnlock,
    /// The local day it was set on; it ends at midnight.
    day: Date,
    tries_left: u8,
}

impl PinWindow {
    fn open(&self, today: Date) -> bool {
        let (app, wall) = self.since.elapsed();
        window_open(self.day, today, app, wall)
    }
}

/// What a PIN unlock did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "ts", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PinOutcome {
    /// Open now.
    pub unlocked: bool,
    /// Wrong PINs left; 0 means the window has ended and only the password works.
    pub tries_left: u8,
}

/// Why the last automatic backup didn't work, for the bell.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackupProblem {
    /// Part of the data file is damaged, so it can't all be read.
    DataDamaged,
    /// The backup couldn't be written (disk full, folder not allowed...).
    NotSaved,
}

#[derive(Default)]
struct Inner {
    session: Option<Session>,
    /// The key of a vault that was unlocked while its data file couldn't be used, so the
    /// unlock screen can restore a backup. Wiped by locking, a restore or a new unlock.
    rescue: Option<Arc<Vault>>,
    /// That key came from the recovery key, so a new password is asked for after the restore.
    rescue_by_recovery_key: bool,
    /// The last automatic backup failed.
    backup_problem: Option<BackupProblem>,
    backoff: Backoff,
    /// A backup file the user picked with the file dialog, until it is restored.
    picked_backup: Option<PathBuf>,
    /// The last full unlock, while the app runs.
    full_unlock: Option<FullUnlock>,
    /// Quick unlock's window, while it is open.
    pin: Option<PinWindow>,
    /// A sync file the user picked, until it is brought in.
    picked_sync: Option<PathBuf>,
}

/// The `source` that means "the file picked with the dialog".
pub const PICKED_BACKUP: &str = "picked";

/// Turn a secret that arrived over IPC into a wiped-on-drop secret, wiping the
/// original buffer too.
pub fn take_secret(text: String) -> SecretString {
    let text = Zeroizing::new(text);
    SecretString::from(text.as_str())
}

/// Run blocking work (Argon2, file writes) off the async runtime.
async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Result<T, CommandError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|_| CommandError::StorageError)
}

/// The vault and database for one data folder.
pub struct VaultSession {
    data_dir: Option<PathBuf>,
    inner: Mutex<Inner>,
}

impl VaultSession {
    /// `data_dir` is `None` when the app data folder couldn't be found or
    /// created; every command then reports `storage_error`.
    pub fn new(data_dir: Option<PathBuf>) -> Self {
        Self {
            data_dir,
            inner: Mutex::new(Inner::default()),
        }
    }

    fn vault_dir(&self) -> Result<VaultDir, CommandError> {
        self.data_dir
            .as_ref()
            .map(VaultDir::new)
            .ok_or(CommandError::StorageError)
    }

    fn data_dir(&self) -> Result<PathBuf, CommandError> {
        self.data_dir.clone().ok_or(CommandError::StorageError)
    }

    /// needs_setup, locked or unlocked.
    pub async fn status(&self) -> Result<VaultStatus, CommandError> {
        let vault_dir = self.vault_dir()?;
        let inner = self.inner.lock().await;
        Ok(if inner.session.is_some() {
            VaultStatus::Unlocked
        } else if vault_dir.exists() {
            VaultStatus::Locked
        } else {
            VaultStatus::NeedsSetup
        })
    }

    /// Open the data file that belongs to `vault`. It must be there: an empty one is only
    /// ever made by setup or a restore. Before a new version changes the file, a backup of it
    /// is saved; without that backup nothing is changed.
    async fn open(&self, vault: &Arc<Vault>) -> Result<Session, CommandError> {
        let path = database_path(&self.data_dir()?);
        let pool = db::open_existing(&path, vault.dek())
            .await
            .map_err(open_error)?;
        let store = SqliteStore::new(pool);
        let opened = self.bring_up_to_date(store.clone(), vault).await;
        if opened.is_err() {
            store.pool().close().await;
        }
        opened
    }

    async fn bring_up_to_date(
        &self,
        store: SqliteStore,
        vault: &Arc<Vault>,
    ) -> Result<Session, CommandError> {
        if db::needs_upgrade(store.pool()).await.map_err(open_error)? {
            self.backup_before_upgrade(&store, vault).await?;
        }
        db::migrate(store.pool()).await.map_err(open_error)?;
        Self::start_session(store, vault).await
    }

    async fn start_session(
        store: SqliteStore,
        vault: &Arc<Vault>,
    ) -> Result<Session, CommandError> {
        let user = store
            .initialize_local_owner(LOCAL_USER_NAME)
            .await
            .map_err(open_error)?;
        Ok(Session {
            store,
            owner: user.id,
            vault: Arc::clone(vault),
            needs_new_password: false,
        })
    }

    async fn backup_before_upgrade(
        &self,
        store: &SqliteStore,
        vault: &Vault,
    ) -> Result<(), CommandError> {
        let bytes =
            self.backup_bytes(store, vault)
                .await
                .map_err(|e| match backup_problem(&e) {
                    BackupProblem::DataDamaged => CommandError::DataDamaged,
                    BackupProblem::NotSaved => CommandError::UpgradeNotSafe,
                })?;
        let dir = backups_dir(&self.data_dir()?);
        let now = time::OffsetDateTime::now_utc();
        blocking(move || backup::save_in_folder(&dir, BackupKind::BeforeUpgrade, now, &bytes))
            .await?
            .map_err(|_| CommandError::UpgradeNotSafe)?;
        Ok(())
    }

    /// Open the data file for an unlocked vault. When the file is damaged or gone, keep the
    /// key so the unlock screen can restore a backup.
    async fn open_or_rescue(
        &self,
        inner: &mut Inner,
        vault: Vault,
    ) -> Result<Session, CommandError> {
        let vault = Arc::new(vault);
        inner.rescue = None;
        let opened = self.open(&vault).await;
        if let Err(CommandError::DataDamaged | CommandError::DataMissing) = opened {
            inner.rescue = Some(vault);
        }
        opened
    }

    /// The open database and its owner, for data commands. Waits for a running
    /// vault command instead of answering `busy`.
    pub async fn data(&self) -> Result<(SqliteStore, OwnerId), CommandError> {
        let inner = self.inner.lock().await;
        let session = inner.session.as_ref().ok_or(CommandError::Locked)?;
        Ok((session.store.clone(), session.owner))
    }

    /// First-run setup. Returns the recovery key text, to be shown once.
    pub async fn setup(&self, password: SecretString) -> Result<SecretString, CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        let vault_dir = self.vault_dir()?;
        create_private_dir(vault_dir.dir()).map_err(|_| CommandError::StorageError)?;
        if vault_dir.exists() {
            return Err(CommandError::AlreadySetUp);
        }
        // A data file with no key left can't be opened again; keep it, out of the way.
        let dir = self.data_dir()?;
        let now = time::OffsetDateTime::now_utc();
        blocking(move || db::set_aside(&dir, now))
            .await?
            .map_err(|_| CommandError::StorageError)?;
        let (vault, key) = blocking(move || vault_dir.create(&password)).await??;
        let shown = key.display();
        drop(key);
        let vault = Arc::new(vault);
        let pool = open_encrypted(&database_path(&self.data_dir()?), vault.dek()).await?;
        inner.session = Some(Self::start_session(SqliteStore::new(pool), &vault).await?);
        inner.backoff.record_success();
        inner.full_unlock = Some(FullUnlock::now());
        Ok(shown)
    }

    /// Record that the user ticked "I saved my recovery key".
    pub async fn confirm_recovery_saved(&self) -> Result<(), CommandError> {
        let inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        let session = inner.session.as_ref().ok_or(CommandError::Locked)?;
        let now = shiftbook_core::dates::format_timestamp(time::OffsetDateTime::now_utc());
        session
            .store
            .set_setting(session.owner, RECOVERY_SAVED_KEY, &now)
            .await?;
        Ok(())
    }

    /// Unlock with the password or the recovery key. After five failures each
    /// further failure waits longer before answering (1 s doubling to 60 s).
    /// Returns true when the user must now choose a new password (recovery key).
    pub async fn unlock(
        &self,
        secret: SecretString,
        kind: SecretKind,
    ) -> Result<bool, CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        if let Some(session) = inner.session.as_ref() {
            return Ok(session.needs_new_password);
        }
        let vault_dir = self.vault_dir()?;
        let result = blocking(move || match kind {
            SecretKind::Password => vault_dir.unlock_with_password(&secret),
            SecretKind::RecoveryKey => vault_dir.unlock_with_recovery_key(&secret),
        })
        .await?;
        match result {
            Ok(vault) => {
                inner.backoff.record_success();
                inner.rescue_by_recovery_key = kind == SecretKind::RecoveryKey;
                let mut session = self.open_or_rescue(&mut inner, vault).await?;
                session.needs_new_password = kind == SecretKind::RecoveryKey;
                let needs = session.needs_new_password;
                inner.session = Some(session);
                // A new window starts; today's PIN is asked for again.
                inner.full_unlock = Some(FullUnlock::now());
                inner.pin = None;
                Ok(needs)
            }
            Err(VaultError::UnlockFailed) => {
                let delay = inner.backoff.record_failure();
                Self::wait(delay).await;
                Err(CommandError::UnlockFailed)
            }
            Err(other) => Err(other.into()),
        }
    }

    async fn wait(delay: Duration) {
        if !delay.is_zero() {
            let _ = blocking(move || std::thread::sleep(delay)).await;
        }
    }

    /// Close the database and wipe the key. Safe to call when already locked.
    pub async fn lock(&self) -> Result<(), CommandError> {
        let mut inner = self.inner.lock().await;
        inner.rescue = None;
        if let Some(session) = inner.session.take() {
            session.store.pool().close().await;
            drop(session);
        }
        Ok(())
    }

    /// Check the password while unlocked (to turn on fingerprint unlock). Failures count
    /// towards the same wait as unlocking.
    pub async fn check_password(&self, password: SecretString) -> Result<(), CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        if inner.session.is_none() {
            return Err(CommandError::Locked);
        }
        let vault_dir = self.vault_dir()?;
        match blocking(move || vault_dir.unlock_with_password(&password).map(|_| ())).await? {
            Ok(()) => {
                inner.backoff.record_success();
                Ok(())
            }
            Err(VaultError::UnlockFailed) => {
                let delay = inner.backoff.record_failure();
                Self::wait(delay).await;
                Err(CommandError::UnlockFailed)
            }
            Err(other) => Err(other.into()),
        }
    }

    /// Change the master password (needs the current one and an unlocked app).
    pub async fn change_password(
        &self,
        current: SecretString,
        new: SecretString,
    ) -> Result<(), CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        if inner.session.is_none() {
            return Err(CommandError::Locked);
        }
        let vault_dir = self.vault_dir()?;
        match blocking(move || vault_dir.change_password(&current, &new)).await? {
            Ok(()) => {
                inner.backoff.record_success();
                inner.pin = None;
                Ok(())
            }
            Err(VaultError::UnlockFailed) => {
                let delay = inner.backoff.record_failure();
                Self::wait(delay).await;
                Err(CommandError::UnlockFailed)
            }
            Err(other) => Err(other.into()),
        }
    }
}

impl VaultSession {
    /// Set a new password without the old one. Only straight after a
    /// recovery-key unlock (the owner decided to ask for one at once).
    pub async fn set_new_password(&self, new: SecretString) -> Result<(), CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        let session = inner.session.as_mut().ok_or(CommandError::Locked)?;
        if !session.needs_new_password {
            return Err(CommandError::NotAllowed);
        }
        let vault_dir = self.vault_dir()?;
        let vault = Arc::clone(&session.vault);
        blocking(move || vault_dir.reset_password(&vault, &new)).await??;
        session.needs_new_password = false;
        inner.pin = None;
        Ok(())
    }

    /// Make a new recovery key (needs the password); the old key stops working.
    /// Returns the new key text, shown once.
    pub async fn regenerate_recovery_key(
        &self,
        password: SecretString,
    ) -> Result<SecretString, CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        if inner.session.is_none() {
            return Err(CommandError::Locked);
        }
        let vault_dir = self.vault_dir()?;
        match blocking(move || vault_dir.regenerate_recovery_key(&password)).await? {
            Ok(key) => {
                inner.backoff.record_success();
                inner.pin = None;
                Ok(key.display())
            }
            Err(VaultError::UnlockFailed) => {
                let delay = inner.backoff.record_failure();
                Self::wait(delay).await;
                Err(CommandError::UnlockFailed)
            }
            Err(other) => Err(other.into()),
        }
    }
}

impl VaultSession {
    /// Start today's PIN window: wrap the open vault's key under `pin` and keep that in memory
    /// until the window ends. Needs the app unlocked within the window of a full unlock.
    pub async fn start_quick_unlock(
        &self,
        pin: SecretString,
        today: Date,
    ) -> Result<(), CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        let session = inner.session.as_ref().ok_or(CommandError::Locked)?;
        if !valid_pin(pin.expose_secret()) {
            return Err(CommandError::InvalidInput);
        }
        let since = inner.full_unlock.ok_or(CommandError::NotAllowed)?;
        let (app, wall) = since.elapsed();
        if !window_open(today, today, app, wall) {
            return Err(CommandError::NotAllowed);
        }
        let vault = Arc::clone(&session.vault);
        let vault_dir = self.vault_dir()?;
        let wrap = blocking(move || vault_dir.wrap_for_pin(&vault, &pin)).await??;
        inner.pin = Some(PinWindow {
            wrap,
            since,
            day: today,
            tries_left: PIN_TRIES,
        });
        Ok(())
    }

    /// Turn Quick unlock on from Settings: check the password, then start today's window.
    pub async fn enable_quick_unlock(
        &self,
        password: SecretString,
        pin: SecretString,
        today: Date,
    ) -> Result<(), CommandError> {
        {
            let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
            if inner.session.is_none() {
                return Err(CommandError::Locked);
            }
            if !valid_pin(pin.expose_secret()) {
                return Err(CommandError::InvalidInput);
            }
            let vault_dir = self.vault_dir()?;
            match blocking(move || vault_dir.unlock_with_password(&password)).await? {
                Ok(checked) => {
                    drop(checked);
                    inner.backoff.record_success();
                }
                Err(VaultError::UnlockFailed) => {
                    let delay = inner.backoff.record_failure();
                    Self::wait(delay).await;
                    return Err(CommandError::UnlockFailed);
                }
                Err(other) => return Err(other.into()),
            }
        }
        self.start_quick_unlock(pin, today).await
    }

    /// True when a PIN can open the app now (`today` is the local day).
    pub async fn quick_unlock_ready(&self, today: Date) -> Result<bool, CommandError> {
        let mut inner = self.inner.lock().await;
        let open = inner.pin.as_ref().is_some_and(|w| w.open(today));
        if !open {
            inner.pin = None;
        }
        Ok(open)
    }

    /// End the window now ("Use my password instead", a sleep the page saw, or turning Quick
    /// unlock off). The wrapped key is wiped.
    pub async fn end_quick_unlock(&self) -> Result<(), CommandError> {
        self.inner.lock().await.pin = None;
        Ok(())
    }

    /// Unlock with the PIN inside the window. A wrong PIN uses up one of the tries; after the
    /// last one the wrapped key is wiped and only the password or recovery key can open the
    /// app. Outside the window: `NotAllowed`.
    pub async fn unlock_with_pin(
        &self,
        pin: SecretString,
        today: Date,
    ) -> Result<PinOutcome, CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        if inner.session.is_some() {
            return Ok(PinOutcome {
                unlocked: true,
                tries_left: PIN_TRIES,
            });
        }
        let window = inner.pin.take().ok_or(CommandError::NotAllowed)?;
        if !window.open(today) {
            return Err(CommandError::NotAllowed);
        }
        let (result, mut window) = blocking(move || {
            let result = if valid_pin(pin.expose_secret()) {
                window.wrap.unlock(&pin)
            } else {
                Err(VaultError::UnlockFailed)
            };
            (result, window)
        })
        .await?;
        match result {
            Ok(vault) => {
                inner.session = Some(self.open(&Arc::new(vault)).await?);
                window.tries_left = PIN_TRIES;
                inner.pin = Some(window);
                Ok(PinOutcome {
                    unlocked: true,
                    tries_left: PIN_TRIES,
                })
            }
            Err(VaultError::UnlockFailed) => {
                window.tries_left = window.tries_left.saturating_sub(1);
                let tries_left = window.tries_left;
                if tries_left > 0 {
                    inner.pin = Some(window);
                }
                Ok(PinOutcome {
                    unlocked: false,
                    tries_left,
                })
            }
            Err(other) => Err(other.into()),
        }
    }
}

impl VaultSession {
    /// Delete the database and the vault so the app starts again at setup. Needs
    /// only the typed confirmation word: it works while locked, for someone who has
    /// lost both the password and the recovery key. Closes the database first.
    pub async fn delete_all_data(&self, typed: &str) -> Result<(), CommandError> {
        if !shiftbook_core::wipe::confirms_delete(typed) {
            return Err(CommandError::InvalidInput);
        }
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        let dir = self.data_dir()?;
        if let Some(session) = inner.session.take() {
            session.store.pool().close().await;
            drop(session);
        }
        inner.pin = None;
        inner.rescue = None;
        inner.backup_problem = None;
        inner.full_unlock = None;
        blocking(move || delete_local_data(&dir))
            .await?
            .map_err(|_| CommandError::StorageError)?;
        inner.backoff.record_success();
        Ok(())
    }
}

impl VaultSession {
    /// Make a backup of all data, as file bytes.
    async fn backup_bytes(
        &self,
        store: &SqliteStore,
        vault: &Vault,
    ) -> Result<Vec<u8>, BackupError> {
        let vault_dir = self.vault_dir().map_err(|_| BackupError::Vault)?;
        backup::create_backup(
            store,
            &vault_dir,
            vault.dek(),
            env!("CARGO_PKG_VERSION"),
            time::OffsetDateTime::now_utc(),
        )
        .await
    }

    /// Back up to a file the user chose.
    pub async fn backup_to(&self, path: PathBuf) -> Result<(), CommandError> {
        let inner = self.inner.lock().await;
        let session = inner.session.as_ref().ok_or(CommandError::Locked)?;
        let bytes = self
            .backup_bytes(&session.store, &session.vault)
            .await
            .map_err(open_backup_error)?;
        drop(inner);
        blocking(move || backup::save_at(&path, &bytes))
            .await?
            .map_err(|_| CommandError::StorageError)
    }

    /// Why the last automatic backup failed, if it did.
    pub async fn backup_problem(&self) -> Result<Option<BackupProblem>, CommandError> {
        let inner = self.inner.lock().await;
        if inner.session.is_none() {
            return Err(CommandError::Locked);
        }
        Ok(inner.backup_problem)
    }

    /// Make the daily automatic backup if one is due, and remember whether it worked.
    /// Returns true if it made one.
    pub async fn automatic_backup(&self) -> Result<bool, CommandError> {
        let made = self.make_automatic_backup().await;
        let problem = match made {
            Err(CommandError::Locked) => return made,
            // Not due: today's backup is there after all. That says nothing about damage.
            Ok(false) => {
                let mut inner = self.inner.lock().await;
                if inner.backup_problem == Some(BackupProblem::NotSaved) {
                    inner.backup_problem = None;
                }
                return made;
            }
            Ok(true) => None,
            Err(CommandError::DataDamaged) => Some(BackupProblem::DataDamaged),
            Err(_) => Some(BackupProblem::NotSaved),
        };
        self.inner.lock().await.backup_problem = problem;
        made
    }

    async fn make_automatic_backup(&self) -> Result<bool, CommandError> {
        let dir = backups_dir(&self.data_dir()?);
        let now = time::OffsetDateTime::now_utc();
        let check = dir.clone();
        if !blocking(move || backup::automatic_due(&check, now))
            .await?
            .map_err(|_| CommandError::StorageError)?
        {
            return Ok(false);
        }
        let inner = self.inner.lock().await;
        let session = inner.session.as_ref().ok_or(CommandError::Locked)?;
        let bytes = self
            .backup_bytes(&session.store, &session.vault)
            .await
            .map_err(open_backup_error)?;
        drop(inner);
        blocking(move || backup::save_in_folder(&dir, BackupKind::Automatic, now, &bytes))
            .await?
            .map_err(|_| CommandError::StorageError)?;
        Ok(true)
    }

    /// The automatic and safety backups, newest first. Backups can also be listed, checked
    /// and restored from the unlock screen once the password was right but the data file
    /// couldn't be used.
    pub async fn list_backups(&self) -> Result<Vec<BackupFile>, CommandError> {
        self.inner.lock().await.key()?;
        let dir = backups_dir(&self.data_dir()?);
        blocking(move || backup::list_backups(&dir))
            .await?
            .map_err(|_| CommandError::StorageError)
    }

    /// Remember a file the user picked, for [`PICKED_BACKUP`].
    pub async fn set_picked_backup(&self, path: PathBuf) -> Result<(), CommandError> {
        let mut inner = self.inner.lock().await;
        inner.key()?;
        inner.picked_backup = Some(path);
        Ok(())
    }

    fn source_path(&self, inner: &Inner, source: &str) -> Result<PathBuf, CommandError> {
        if source == PICKED_BACKUP {
            return inner.picked_backup.clone().ok_or(CommandError::NotFound);
        }
        backup::backup_path(&backups_dir(&self.data_dir()?), source).ok_or(CommandError::NotFound)
    }

    /// Read and decrypt a backup. With no secret it tries the key that is
    /// unlocked now (any backup made on this computer).
    async fn open_source(
        &self,
        inner: &mut Inner,
        source: &str,
        secret: Option<(SecretString, SecretKind)>,
    ) -> Result<backup::OpenedBackup, CommandError> {
        let path = self.source_path(inner, source)?;
        self.open_file(inner, path, secret).await
    }

    /// Read and decrypt a backup or sync file at `path`.
    async fn open_file(
        &self,
        inner: &mut Inner,
        path: PathBuf,
        secret: Option<(SecretString, SecretKind)>,
    ) -> Result<backup::OpenedBackup, CommandError> {
        let vault = inner.key()?;
        // Not read from the data file, which may be the damaged thing being replaced.
        let schema = db::latest_schema();
        let vault_dir = self.vault_dir()?;
        let result = blocking(move || {
            let bytes = backup::read_backup_file(&path)?;
            let key = match &secret {
                None => BackupKey::Current(vault.dek()),
                Some((text, kind)) => BackupKey::Secret(text, kind.for_backup()),
            };
            backup::open_backup(&bytes, key, &vault_dir, schema)
        })
        .await?;
        match result {
            Ok(opened) => Ok(opened),
            Err(BackupError::UnlockFailed) => {
                let delay = inner.backoff.record_failure();
                Self::wait(delay).await;
                Err(CommandError::UnlockFailed)
            }
            Err(other) => Err(other.into()),
        }
    }

    /// Check a backup and say what it holds. Changes nothing.
    pub async fn check_backup(
        &self,
        source: &str,
        secret: Option<(SecretString, SecretKind)>,
    ) -> Result<BackupSummary, CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        Ok(self
            .open_source(&mut inner, source, secret)
            .await?
            .summary())
    }

    /// Replace all data with a backup's: check it, save a safety backup of the
    /// current data, then replace everything in one transaction. When the data file is
    /// damaged or gone, the backup goes into a new file instead and the old one is kept.
    pub async fn restore_backup(
        &self,
        source: &str,
        secret: Option<(SecretString, SecretKind)>,
    ) -> Result<BackupSummary, CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        let opened = self.open_source(&mut inner, source, secret).await?;
        match self.restore_in_place(&mut inner, &opened).await {
            Err(CommandError::DataDamaged | CommandError::Locked) => {
                self.restore_into_new_file(&mut inner, &opened).await?;
            }
            other => other?,
        }
        inner.backup_problem = None;
        if source == PICKED_BACKUP {
            inner.picked_backup = None;
        }
        Ok(opened.summary())
    }

    /// The usual restore, into the open data file. `Locked` when there isn't one.
    async fn restore_in_place(
        &self,
        inner: &mut Inner,
        opened: &backup::OpenedBackup,
    ) -> Result<(), CommandError> {
        let session = inner.session.as_mut().ok_or(CommandError::Locked)?;
        let safety = self
            .backup_bytes(&session.store, &session.vault)
            .await
            .map_err(open_backup_error)?;
        let dir = backups_dir(&self.data_dir()?);
        let now = time::OffsetDateTime::now_utc();
        blocking(move || backup::save_in_folder(&dir, BackupKind::BeforeRestore, now, &safety))
            .await?
            .map_err(|_| CommandError::StorageError)?;
        backup::restore_backup(&session.store, opened)
            .await
            .map_err(open_backup_error)?;
        let user = session
            .store
            .initialize_local_owner(LOCAL_USER_NAME)
            .await
            .map_err(open_error)?;
        session.owner = user.id;
        Ok(())
    }

    /// Restore into a new data file, made complete under another name first. Only then is the
    /// damaged file moved aside (it is kept) and the new one put in its place.
    async fn restore_into_new_file(
        &self,
        inner: &mut Inner,
        opened: &backup::OpenedBackup,
    ) -> Result<(), CommandError> {
        let vault = inner.key()?;
        let dir = self.data_dir()?;
        // One left by a restore that was cut off is started again.
        let folder = dir.join(db::RESTORING_FOLDER);
        let clear = dir.clone();
        blocking(move || db::clear_restoring(&clear))
            .await?
            .map_err(|_| CommandError::StorageError)?;
        let made = async {
            let pool = open_encrypted(&database_path(&folder), vault.dek()).await?;
            let store = SqliteStore::new(pool);
            let filled = backup::restore_backup(&store, opened).await;
            store.pool().close().await;
            filled.map_err(CommandError::from)
        }
        .await;
        if let Err(e) = made {
            let _ = blocking(move || db::clear_restoring(&dir)).await;
            return Err(e);
        }
        let needs_new_password = match inner.session.take() {
            Some(session) => {
                session.store.pool().close().await;
                session.needs_new_password
            }
            None => inner.rescue_by_recovery_key,
        };
        // Until the new file is open, the key stays so the restore can be tried again.
        inner.rescue = Some(Arc::clone(&vault));
        let now = time::OffsetDateTime::now_utc();
        blocking(move || {
            db::set_aside(&dir, now)?;
            std::fs::rename(database_path(&folder), database_path(&dir))?;
            db::clear_restoring(&dir)
        })
        .await?
        .map_err(|_| CommandError::StorageError)?;
        let mut session = self.open(&vault).await?;
        session.needs_new_password = needs_new_password;
        inner.session = Some(session);
        inner.rescue = None;
        Ok(())
    }
}

/// A storage error while opening or reading the whole data file: damage has its own code.
fn open_error(e: StorageError) -> CommandError {
    if e.is_damage() {
        CommandError::DataDamaged
    } else {
        e.into()
    }
}

/// The same for a backup of the data file.
fn open_backup_error(e: BackupError) -> CommandError {
    match e {
        BackupError::Storage(e) => open_error(e),
        other => other.into(),
    }
}

fn backup_problem(e: &BackupError) -> BackupProblem {
    match e {
        BackupError::Storage(e) if e.is_damage() => BackupProblem::DataDamaged,
        _ => BackupProblem::NotSaved,
    }
}

impl Inner {
    /// The unlocked key: of the open session, or kept for a restore.
    fn key(&self) -> Result<Arc<Vault>, CommandError> {
        self.session
            .as_ref()
            .map(|s| &s.vault)
            .or(self.rescue.as_ref())
            .map(Arc::clone)
            .ok_or(CommandError::Locked)
    }
}

impl VaultSession {
    /// When this device last swapped a sync file (UTC, RFC 3339), if ever.
    pub async fn last_swap(&self) -> Result<Option<String>, CommandError> {
        if self.inner.lock().await.session.is_none() {
            return Err(CommandError::Locked);
        }
        let dir = self.data_dir()?;
        Ok(blocking(move || sync::last_swap(&dir))
            .await?
            .map(shiftbook_core::dates::format_timestamp))
    }

    /// Make a sync file (a backup of everything; the other side merges it) at `path`.
    pub async fn sync_file_to(&self, path: PathBuf) -> Result<(), CommandError> {
        self.backup_to(path).await?;
        let dir = self.data_dir()?;
        let now = time::OffsetDateTime::now_utc();
        blocking(move || sync::note_swap(&dir, now))
            .await?
            .map_err(|_| CommandError::StorageError)
    }

    /// Remember a sync file the user picked.
    pub async fn set_picked_sync(&self, path: PathBuf) -> Result<(), CommandError> {
        let mut inner = self.inner.lock().await;
        if inner.session.is_none() {
            return Err(CommandError::Locked);
        }
        inner.picked_sync = Some(path);
        Ok(())
    }

    /// What bringing the picked sync file in would do (or, with `apply`, does: after a safety
    /// backup, the same way as a restore).
    pub async fn merge_sync(
        &self,
        secret: Option<(SecretString, SecretKind)>,
        apply: bool,
    ) -> Result<sync::SyncReport, CommandError> {
        let mut inner = self.inner.try_lock().map_err(|_| CommandError::Busy)?;
        let path = inner.picked_sync.clone().ok_or(CommandError::NotFound)?;
        let opened = self.open_file(&mut inner, path, secret).await?;
        let session = inner.session.as_ref().ok_or(CommandError::Locked)?;
        let dir = self.data_dir()?;
        let check = dir.clone();
        let last = blocking(move || sync::last_swap(&check)).await?;
        if apply {
            let safety = self
                .backup_bytes(&session.store, &session.vault)
                .await
                .map_err(open_backup_error)?;
            let folder = backups_dir(&dir);
            let now = time::OffsetDateTime::now_utc();
            blocking(move || {
                backup::save_in_folder(&folder, BackupKind::BeforeRestore, now, &safety)
            })
            .await?
            .map_err(|_| CommandError::StorageError)?;
        }
        let report = sync::merge_backup(&session.store, &opened, last, apply).await?;
        if apply {
            let now = time::OffsetDateTime::now_utc();
            blocking(move || sync::note_swap(&dir, now))
                .await?
                .map_err(|_| CommandError::StorageError)?;
            inner.picked_sync = None;
        }
        Ok(report)
    }
}

/// Expose the recovery key text for its one trip to the WebView.
pub fn reveal_once(key: SecretString) -> String {
    key.expose_secret().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::test_support::{block_on, TempDir};

    fn s(text: &str) -> SecretString {
        take_secret(text.to_string())
    }

    #[test]
    fn errors_cross_ipc_as_plain_codes() {
        assert_eq!(
            serde_json::to_value(CommandError::UnlockFailed).unwrap(),
            "unlock_failed"
        );
        assert_eq!(
            serde_json::to_value(CommandError::WeakPassword).unwrap(),
            "weak_password"
        );
        assert_eq!(serde_json::to_value(CommandError::Busy).unwrap(), "busy");
        assert_eq!(
            serde_json::to_value(VaultStatus::NeedsSetup).unwrap(),
            "needs_setup"
        );
        assert_eq!(SecretKind::parse("password"), Some(SecretKind::Password));
        assert_eq!(
            SecretKind::parse("recovery_key"),
            Some(SecretKind::RecoveryKey)
        );
        assert_eq!(SecretKind::parse("Password"), None);
    }

    #[test]
    fn no_data_folder_means_storage_error() {
        let session = VaultSession::new(None);
        assert_eq!(block_on(session.status()), Err(CommandError::StorageError));
    }

    /// The full flow with real (calibrated) Argon2 parameters.
    #[test]
    fn setup_lock_unlock_change_password() {
        let dir = TempDir::new("flow");
        let session = VaultSession::new(Some(dir.0.clone()));
        block_on(async {
            assert_eq!(session.status().await, Ok(VaultStatus::NeedsSetup));
            assert_eq!(
                session
                    .unlock(s("whatever password"), SecretKind::Password)
                    .await,
                Err(CommandError::NotSetUp)
            );
            assert_eq!(
                session.setup(s("too short")).await.err(),
                Some(CommandError::WeakPassword)
            );
            let key = reveal_once(session.setup(s("first password 1")).await.unwrap());
            assert_eq!(key.len(), 52 + 12);
            assert_eq!(session.status().await, Ok(VaultStatus::Unlocked));
            session.confirm_recovery_saved().await.unwrap();
            assert_eq!(
                session.setup(s("first password 1")).await.err(),
                Some(CommandError::AlreadySetUp)
            );

            session.lock().await.unwrap();
            assert_eq!(session.status().await, Ok(VaultStatus::Locked));
            assert_eq!(
                session.confirm_recovery_saved().await,
                Err(CommandError::Locked)
            );
            assert_eq!(
                session
                    .change_password(s("first password 1"), s("second password 2"))
                    .await,
                Err(CommandError::Locked)
            );
            assert_eq!(
                session
                    .unlock(s("wrong password!!"), SecretKind::Password)
                    .await,
                Err(CommandError::UnlockFailed)
            );
            session
                .unlock(s("first password 1"), SecretKind::Password)
                .await
                .unwrap();
            assert_eq!(session.status().await, Ok(VaultStatus::Unlocked));

            assert_eq!(
                session
                    .change_password(s("not current pw"), s("second password 2"))
                    .await,
                Err(CommandError::UnlockFailed)
            );
            assert_eq!(
                session
                    .change_password(s("first password 1"), s("short"))
                    .await,
                Err(CommandError::WeakPassword)
            );
            session
                .change_password(s("first password 1"), s("second password 2"))
                .await
                .unwrap();
            session.lock().await.unwrap();
            assert_eq!(
                session
                    .unlock(s("first password 1"), SecretKind::Password)
                    .await,
                Err(CommandError::UnlockFailed)
            );
            assert_eq!(
                session
                    .unlock(s(&key.to_lowercase()), SecretKind::RecoveryKey)
                    .await,
                Ok(true),
                "a recovery-key unlock asks for a new password"
            );
            assert!(session.data().await.is_ok());
            assert_eq!(
                session.set_new_password(s("short")).await,
                Err(CommandError::WeakPassword)
            );
            session
                .set_new_password(s("third password 3"))
                .await
                .unwrap();
            assert_eq!(
                session.set_new_password(s("fourth password 4")).await,
                Err(CommandError::NotAllowed),
                "only once, straight after the recovery unlock"
            );
            session.lock().await.unwrap();
            assert_eq!(session.data().await.err(), Some(CommandError::Locked));
            assert_eq!(
                session
                    .unlock(s("second password 2"), SecretKind::Password)
                    .await,
                Err(CommandError::UnlockFailed)
            );
            assert_eq!(
                session
                    .unlock(s("third password 3"), SecretKind::Password)
                    .await,
                Ok(false)
            );
            assert_eq!(
                session.set_new_password(s("fourth password 4")).await,
                Err(CommandError::NotAllowed)
            );
            assert_eq!(
                session
                    .regenerate_recovery_key(s("wrong password!!"))
                    .await
                    .err(),
                Some(CommandError::UnlockFailed)
            );
            let new_key = reveal_once(
                session
                    .regenerate_recovery_key(s("third password 3"))
                    .await
                    .unwrap(),
            );
            assert_ne!(new_key, key);
            session.lock().await.unwrap();
            assert_eq!(
                session.unlock(s(&key), SecretKind::RecoveryKey).await,
                Err(CommandError::UnlockFailed)
            );
            assert_eq!(
                session.unlock(s(&new_key), SecretKind::RecoveryKey).await,
                Ok(true)
            );
            session.lock().await.unwrap();
            session.lock().await.unwrap();
        });
    }

    #[test]
    fn backups_restore_and_keep_a_safety_copy() {
        let dir = TempDir::new("backups");
        let session = VaultSession::new(Some(dir.0.clone()));
        block_on(async {
            assert_eq!(session.list_backups().await, Err(CommandError::Locked));
            session.setup(s("first password 1")).await.unwrap();
            let (store, owner) = session.data().await.unwrap();
            store.set_setting(owner, "marker", "kept").await.unwrap();

            assert_eq!(session.automatic_backup().await, Ok(true));
            assert_eq!(session.automatic_backup().await, Ok(false), "once a day");
            let list = session.list_backups().await.unwrap();
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].kind, BackupKind::Automatic);

            store.set_setting(owner, "marker", "changed").await.unwrap();
            let name = list[0].name.clone();
            let summary = session.check_backup(&name, None).await.unwrap();
            assert_eq!(summary.entries, 0);
            assert_eq!(
                session.check_backup("../vault.json", None).await,
                Err(CommandError::NotFound)
            );
            assert_eq!(
                session.check_backup(PICKED_BACKUP, None).await,
                Err(CommandError::NotFound)
            );

            session.restore_backup(&name, None).await.unwrap();
            let (store, owner) = session.data().await.unwrap();
            assert_eq!(
                store.get_setting(owner, "marker").await.unwrap().as_deref(),
                Some("kept")
            );
            let list = session.list_backups().await.unwrap();
            assert!(list.iter().any(|f| f.kind == BackupKind::BeforeRestore));

            // A file that isn't a backup changes nothing.
            let junk = dir.0.join("junk.shiftbak");
            std::fs::write(&junk, b"not a backup").unwrap();
            session.set_picked_backup(junk).await.unwrap();
            assert_eq!(
                session.restore_backup(PICKED_BACKUP, None).await,
                Err(CommandError::BackupInvalid)
            );
            session.lock().await.unwrap();
        });
    }

    const PW: &str = "first password 1";

    /// A set-up data folder with a marker, 200 long settings and one automatic backup, locked.
    async fn with_a_backup(dir: &TempDir) -> VaultSession {
        let session = VaultSession::new(Some(dir.0.clone()));
        session.setup(s(PW)).await.unwrap();
        let (store, owner) = session.data().await.unwrap();
        for i in 0..200 {
            let key = format!("filler_{i}");
            let value = "x".repeat(3000);
            store.set_setting(owner, &key, &value).await.unwrap();
        }
        store.set_setting(owner, "marker", "kept").await.unwrap();
        drop(store);
        assert_eq!(session.automatic_backup().await, Ok(true));
        session.lock().await.unwrap();
        session
    }

    async fn marker(session: &VaultSession) -> Option<String> {
        let (store, owner) = session.data().await.unwrap();
        store.get_setting(owner, "marker").await.unwrap()
    }

    /// Overwrite 8 KB of the data file, from `part` hundredths of the way in.
    fn damage(dir: &TempDir, part: usize) -> Vec<u8> {
        let path = database_path(&dir.0);
        let mut bytes = std::fs::read(&path).unwrap();
        let at = bytes.len() * part / 100;
        for b in &mut bytes[at..at + 8192] {
            *b ^= 0xa5;
        }
        std::fs::write(&path, &bytes).unwrap();
        bytes
    }

    fn set_aside_files(dir: &TempDir) -> Vec<Vec<u8>> {
        std::fs::read_dir(&dir.0)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                let name = p.file_name().unwrap().to_str().unwrap();
                name.starts_with(db::SET_ASIDE_PREFIX)
            })
            .map(|p| std::fs::read(p).unwrap())
            .collect()
    }

    #[test]
    fn a_damaged_or_missing_file_is_restored_from_the_unlock_screen() {
        for missing in [false, true] {
            let dir = TempDir::new("rescue");
            block_on(async {
                let session = with_a_backup(&dir).await;
                let path = database_path(&dir.0);
                let (left, code) = if missing {
                    std::fs::remove_file(&path).unwrap();
                    (Vec::new(), CommandError::DataMissing)
                } else {
                    (vec![damage(&dir, 0)], CommandError::DataDamaged)
                };

                // Only the right password gets as far as the backups.
                let wrong = session
                    .unlock(s("wrong password!!"), SecretKind::Password)
                    .await;
                assert_eq!(wrong, Err(CommandError::UnlockFailed));
                assert_eq!(session.list_backups().await, Err(CommandError::Locked));

                let unlock = || session.unlock(s(PW), SecretKind::Password);
                assert_eq!(unlock().await, Err(code));
                assert_eq!(session.status().await, Ok(VaultStatus::Locked));
                assert_eq!(session.data().await.err(), Some(CommandError::Locked));
                assert_eq!(path.exists(), !missing, "nothing empty is made");

                // Leaving the screen gives the key up.
                assert_eq!(session.list_backups().await.unwrap().len(), 1);
                session.lock().await.unwrap();
                assert_eq!(session.list_backups().await, Err(CommandError::Locked));

                assert_eq!(unlock().await, Err(code));
                let name = session.list_backups().await.unwrap()[0].name.clone();
                session.check_backup(&name, None).await.unwrap();
                session.restore_backup(&name, None).await.unwrap();
                assert_eq!(session.status().await, Ok(VaultStatus::Unlocked));
                assert_eq!(marker(&session).await.as_deref(), Some("kept"));
                assert_eq!(set_aside_files(&dir), left, "the damaged file is kept");
                assert!(!dir.0.join(db::RESTORING_FOLDER).exists());

                session.lock().await.unwrap();
                assert_eq!(unlock().await, Ok(false));
                assert_eq!(marker(&session).await.as_deref(), Some("kept"));

                // Delete all data takes the damaged file with it.
                session.delete_all_data("DELETE").await.unwrap();
                assert!(set_aside_files(&dir).is_empty());
            });
        }
    }

    #[test]
    fn a_recovery_key_rescue_asks_for_a_new_password() {
        let dir = TempDir::new("rescue-key");
        let session = VaultSession::new(Some(dir.0.clone()));
        block_on(async {
            let key = reveal_once(session.setup(s(PW)).await.unwrap());
            assert_eq!(session.automatic_backup().await, Ok(true));
            session.lock().await.unwrap();
            std::fs::remove_file(database_path(&dir.0)).unwrap();
            assert_eq!(
                session.unlock(s(&key), SecretKind::RecoveryKey).await,
                Err(CommandError::DataMissing)
            );
            let name = session.list_backups().await.unwrap()[0].name.clone();
            session.restore_backup(&name, None).await.unwrap();
            session
                .set_new_password(s("second password 2"))
                .await
                .unwrap();
            session.lock().await.unwrap();
        });
    }

    #[test]
    fn damage_found_while_open_is_reported_and_can_be_restored() {
        let dir = TempDir::new("damage-open");
        block_on(async {
            let session = with_a_backup(&dir).await;
            let damaged = damage(&dir, 60);
            assert_eq!(session.unlock(s(PW), SecretKind::Password).await, Ok(false));
            assert_eq!(session.backup_problem().await, Ok(None));
            // Make today's backup due again.
            let backup = session.list_backups().await.unwrap()[0].name.clone();
            let folder = backups_dir(&dir.0);
            let picked = dir.0.join("elsewhere.shiftbak");
            std::fs::rename(folder.join(&backup), &picked).unwrap();
            assert_eq!(
                session.automatic_backup().await,
                Err(CommandError::DataDamaged)
            );
            assert_eq!(
                session.backup_problem().await,
                Ok(Some(BackupProblem::DataDamaged))
            );
            assert_eq!(marker(&session).await.as_deref(), Some("kept"));

            session.set_picked_backup(picked).await.unwrap();
            session.restore_backup(PICKED_BACKUP, None).await.unwrap();
            assert_eq!(marker(&session).await.as_deref(), Some("kept"));
            assert_eq!(session.backup_problem().await, Ok(None));
            assert_eq!(set_aside_files(&dir).len(), 1);
            assert_eq!(set_aside_files(&dir)[0].len(), damaged.len());
            assert_eq!(session.automatic_backup().await, Ok(true));
            session.lock().await.unwrap();
        });
    }

    #[test]
    fn a_backup_that_cannot_be_saved_is_reported_until_one_is() {
        let dir = TempDir::new("backup-fails");
        let session = VaultSession::new(Some(dir.0.clone()));
        block_on(async {
            session.setup(s(PW)).await.unwrap();
            // A file where the folder should be.
            std::fs::write(backups_dir(&dir.0), b"in the way").unwrap();
            assert!(session.automatic_backup().await.is_err());
            assert_eq!(
                session.backup_problem().await,
                Ok(Some(BackupProblem::NotSaved))
            );
            std::fs::remove_file(backups_dir(&dir.0)).unwrap();
            assert_eq!(session.automatic_backup().await, Ok(true));
            assert_eq!(session.backup_problem().await, Ok(None));

            // The folder was away for a while, with today's backup already in it.
            let away = dir.0.join("away");
            std::fs::rename(backups_dir(&dir.0), &away).unwrap();
            std::fs::write(backups_dir(&dir.0), b"in the way").unwrap();
            assert!(session.automatic_backup().await.is_err());
            std::fs::remove_file(backups_dir(&dir.0)).unwrap();
            std::fs::rename(&away, backups_dir(&dir.0)).unwrap();
            assert_eq!(session.automatic_backup().await, Ok(false));
            assert_eq!(session.backup_problem().await, Ok(None));
            session.lock().await.unwrap();
        });
    }

    #[test]
    fn an_upgrade_is_backed_up_first_or_not_done() {
        let dir = TempDir::new("upgrade");
        let session = VaultSession::new(Some(dir.0.clone()));
        block_on(async {
            session.setup(s(PW)).await.unwrap();
            session.lock().await.unwrap();
            let path = database_path(&dir.0);
            std::fs::remove_file(&path).unwrap();
            let vault = VaultDir::new(&dir.0).unlock_with_password(&s(PW)).unwrap();
            let before = db::latest_schema() - 1;
            let pool = db::create_at_schema(&path, vault.dek(), before)
                .await
                .unwrap();
            let store = SqliteStore::new(pool);
            let user = store.initialize_local_owner(LOCAL_USER_NAME).await.unwrap();
            store.set_setting(user.id, "marker", "kept").await.unwrap();
            store.pool().close().await;
            let old = std::fs::read(&path).unwrap();

            std::fs::write(backups_dir(&dir.0), b"in the way").unwrap();
            assert_eq!(
                session.unlock(s(PW), SecretKind::Password).await,
                Err(CommandError::UpgradeNotSafe)
            );
            assert_eq!(std::fs::read(&path).unwrap(), old, "nothing was changed");
            assert_eq!(session.list_backups().await, Err(CommandError::Locked));

            std::fs::remove_file(backups_dir(&dir.0)).unwrap();
            assert_eq!(session.unlock(s(PW), SecretKind::Password).await, Ok(false));
            assert_eq!(marker(&session).await.as_deref(), Some("kept"));
            let list = session.list_backups().await.unwrap();
            assert_eq!(list.len(), 1);
            assert_eq!(list[0].kind, BackupKind::BeforeUpgrade);
            session.restore_backup(&list[0].name, None).await.unwrap();
            assert_eq!(marker(&session).await.as_deref(), Some("kept"));

            // Only once per upgrade.
            session.lock().await.unwrap();
            assert_eq!(session.unlock(s(PW), SecretKind::Password).await, Ok(false));
            let list = session.list_backups().await.unwrap();
            let made = list.iter().filter(|f| f.kind == BackupKind::BeforeUpgrade);
            assert_eq!(made.count(), 1);
            session.lock().await.unwrap();
        });
    }

    #[test]
    fn setup_moves_a_data_file_with_no_key_out_of_the_way() {
        let dir = TempDir::new("orphan");
        block_on(async {
            std::fs::write(database_path(&dir.0), b"an old file").unwrap();
            let session = VaultSession::new(Some(dir.0.clone()));
            session.setup(s(PW)).await.unwrap();
            assert_eq!(set_aside_files(&dir), [b"an old file".to_vec()]);
            session.lock().await.unwrap();
        });
    }

    #[test]
    fn delete_all_data_starts_again() {
        let dir = TempDir::new("delete");
        let session = VaultSession::new(Some(dir.0.clone()));
        block_on(async {
            session.setup(s("first password 1")).await.unwrap();
            assert_eq!(
                session.delete_all_data("yes").await,
                Err(CommandError::InvalidInput)
            );
            assert_eq!(session.status().await, Ok(VaultStatus::Unlocked));

            // While unlocked: closes the database, then deletes it.
            session.delete_all_data("delete").await.unwrap();
            assert_eq!(session.status().await, Ok(VaultStatus::NeedsSetup));
            assert_eq!(session.data().await.err(), Some(CommandError::Locked));
            assert!(!database_path(&dir.0).exists());

            // While locked, after failed unlocks: no password needed.
            session.setup(s("second password 2")).await.unwrap();
            session.lock().await.unwrap();
            assert_eq!(
                session
                    .unlock(s("forgotten password"), SecretKind::Password)
                    .await,
                Err(CommandError::UnlockFailed)
            );
            session.delete_all_data(" DELETE ").await.unwrap();
            assert_eq!(session.status().await, Ok(VaultStatus::NeedsSetup));

            // A fresh start opens a new, empty database.
            session.setup(s("third password 3")).await.unwrap();
            let (store, owner) = session.data().await.unwrap();
            assert!(store
                .get_setting(owner, RECOVERY_SAVED_KEY)
                .await
                .unwrap()
                .is_none());
            session.lock().await.unwrap();
        });
    }

    /// Quick unlock with a PIN: the tests SECURITY.md lists, with real Argon2 parameters.
    #[test]
    fn quick_unlock_with_a_pin() {
        let dir = TempDir::new("pin");
        let session = VaultSession::new(Some(dir.0.clone()));
        let mon = time::macros::date!(2026 - 10 - 19);
        let tue = time::macros::date!(2026 - 10 - 20);
        block_on(async {
            session.setup(s("first password 1")).await.unwrap();
            let vault_before = std::fs::read(dir.0.join("vault.json")).unwrap();

            // Turning it on needs the password and a 6-digit PIN.
            assert_eq!(
                session
                    .enable_quick_unlock(s("wrong password!!"), s("042917"), mon)
                    .await,
                Err(CommandError::UnlockFailed)
            );
            assert_eq!(
                session
                    .enable_quick_unlock(s("first password 1"), s("4291"), mon)
                    .await,
                Err(CommandError::InvalidInput)
            );
            session
                .enable_quick_unlock(s("first password 1"), s("042917"), mon)
                .await
                .unwrap();

            // Inside the window the PIN opens it, after Lock now too.
            session.lock().await.unwrap();
            assert_eq!(session.quick_unlock_ready(mon).await, Ok(true));
            let opened = session.unlock_with_pin(s("042917"), mon).await.unwrap();
            assert!(opened.unlocked);
            assert_eq!(session.status().await, Ok(VaultStatus::Unlocked));
            assert!(session.data().await.is_ok());

            // Nothing PIN-related on disk: vault.json is unchanged.
            assert_eq!(
                std::fs::read(dir.0.join("vault.json")).unwrap(),
                vault_before
            );

            // Three wrong PINs wipe the wrapped key: the right one then fails.
            session.lock().await.unwrap();
            for left in [2, 1, 0] {
                let wrong = session.unlock_with_pin(s("000000"), mon).await.unwrap();
                assert_eq!((wrong.unlocked, wrong.tries_left), (false, left));
            }
            assert_eq!(
                session.unlock_with_pin(s("042917"), mon).await,
                Err(CommandError::NotAllowed)
            );
            assert_eq!(session.quick_unlock_ready(mon).await, Ok(false));

            // A password unlock starts a new window; today's PIN must be set again.
            session
                .unlock(s("first password 1"), SecretKind::Password)
                .await
                .unwrap();
            assert_eq!(session.quick_unlock_ready(mon).await, Ok(false));
            session.start_quick_unlock(s("042917"), mon).await.unwrap();
            session.lock().await.unwrap();

            // After midnight it asks for the password.
            assert_eq!(
                session.unlock_with_pin(s("042917"), tue).await,
                Err(CommandError::NotAllowed)
            );

            // After a sleep (the wall clock ran on without the app) or 10 hours.
            for (app_back, wall_back) in [(0, 20 * 60), (10 * 3600, 10 * 3600)] {
                session
                    .unlock(s("first password 1"), SecretKind::Password)
                    .await
                    .unwrap();
                session.start_quick_unlock(s("042917"), mon).await.unwrap();
                session.lock().await.unwrap();
                {
                    let mut inner = session.inner.lock().await;
                    let w = inner.pin.as_mut().unwrap();
                    // A computer up for less than 10 hours can't go back that far; the
                    // wall clock still ends the window then.
                    w.since.app = Instant::now()
                        .checked_sub(Duration::from_secs(app_back))
                        .unwrap_or_else(Instant::now);
                    w.since.wall = SystemTime::now() - Duration::from_secs(wall_back);
                }
                assert_eq!(
                    session.unlock_with_pin(s("042917"), mon).await,
                    Err(CommandError::NotAllowed)
                );
            }

            // Changing the password ends the window, and "Use my password instead" too.
            session
                .unlock(s("first password 1"), SecretKind::Password)
                .await
                .unwrap();
            session.start_quick_unlock(s("042917"), mon).await.unwrap();
            session
                .change_password(s("first password 1"), s("second password 2"))
                .await
                .unwrap();
            assert_eq!(session.quick_unlock_ready(mon).await, Ok(false));
            session.start_quick_unlock(s("042917"), mon).await.unwrap();
            session.end_quick_unlock().await.unwrap();
            session.lock().await.unwrap();
            assert_eq!(
                session.unlock_with_pin(s("042917"), mon).await,
                Err(CommandError::NotAllowed)
            );
        });

        // Quitting the app ends it: a new session has no window.
        let again = VaultSession::new(Some(dir.0.clone()));
        block_on(async {
            assert_eq!(again.quick_unlock_ready(mon).await, Ok(false));
            assert_eq!(
                again.unlock_with_pin(s("042917"), mon).await,
                Err(CommandError::NotAllowed)
            );
        });
    }
}
