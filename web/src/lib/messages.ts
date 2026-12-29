import { toApiError } from './api/DataApi';
import type { ApiErrorCode } from './api/DataApi';

const MESSAGES: Record<ApiErrorCode, string> = {
  unlock_failed: "Couldn't unlock. Check your password or recovery key and try again.",
  weak_password: 'Use at least 12 characters for your password.',
  busy: 'Still working on the last request. Please wait a moment and try again.',
  already_set_up: 'Shiftbook is already set up. Restart the app to unlock it.',
  not_set_up: "Shiftbook hasn't been set up yet. Restart the app to set it up.",
  locked: 'Shiftbook is locked. Unlock it first.',
  storage_error:
    "Something went wrong reading or saving your data. Try again, and restart Shiftbook if it keeps happening.",
  invalid_input: "That can't be saved as it is. Check what you typed and try again.",
  too_long: "That's too long to save. Shorten it, or split it over two notes.",
  text_changed: 'This was changed somewhere else since you opened it, so nothing was saved over it.',
  not_found: 'That item no longer exists. It may have been removed.',
  duplicate: 'That name is already used. Pick a different one.',
  tray_managed:
    "This entry's time and tickets come from the Tickets tray. Change them in the tray.",
  not_allowed: "That isn't allowed right now.",
  backup_invalid: "That isn't a Shiftbook backup, or the file is damaged. Try another backup.",
  backup_needs_secret:
    'This backup was made with a different password. Enter the password or recovery key from when it was made.',
  backup_too_new: 'This backup was made by a newer version of Shiftbook. Update Shiftbook, then try again.',
  fingerprint_failed: "Fingerprint didn't unlock it. Use your password.",
  sync_not_paired:
    "This sync file is from a Shiftbook that was set up separately. Restore a backup from the other device first (Settings → Backups), then swap sync files.",
  data_damaged: 'Your password is right, but your data file is damaged. Restore a backup to carry on.',
  data_missing: "Your password is right, but your data file isn't there. Restore a backup to carry on.",
  data_too_new:
    'Your data was last opened by a newer version of Shiftbook. Install that version again, then unlock.',
  upgrade_not_safe:
    "Shiftbook couldn't save a backup before updating your data, so nothing was changed. Free up some disk space and try again.",
  unknown: 'Something went wrong. Please try again.',
};

/** A plain sentence for any error a DataApi call rejected with. */
export function errorMessage(raw: unknown): string {
  return MESSAGES[toApiError(raw).code];
}
