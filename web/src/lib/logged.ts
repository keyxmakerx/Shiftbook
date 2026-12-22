// What Log work and Capture say and undo once a line is logged. A line of tickets alone goes on
// the day's ticket lines, anything else is an entry (crates/core/src/quicklog.rs decides).
import { api } from './api';
import type { Logged } from './api';
import { fmtMinutes } from './format';

/** The numbers of the ticket lines that got time. */
const numbers = (did: Logged) => did.lines.map((l) => l.ticket).join(', ');

/** What to say once `minutes` were logged. */
export function loggedWords(did: Logged, minutes: number): string {
  if (did.lines.length > 0) {
    const [one] = did.lines;
    if (did.lines.length === 1 && one!.before !== null) {
      return `Added ${fmtMinutes(minutes)} to ${one!.ticket}: ${fmtMinutes(one!.minutes)} in all`;
    }
    return `Logged ${fmtMinutes(minutes)} on ${numbers(did)}`;
  }
  const { entry, made } = did;
  if (minutes === 0) return made ? `Done: ${entry.description}` : `${entry.description} is already down for today`;
  if (!made) return `Added ${fmtMinutes(minutes)} to ${entry.description}`;
  return `Logged ${fmtMinutes(minutes)}${entry.tickets.length ? ' on ' + entry.tickets.map((t) => t.number).join(', ') : ''}`;
}

/** Take back what was logged, and nothing else. */
export async function undoLogged(did: Logged, minutes: number): Promise<void> {
  if (did.lines.length > 0) {
    for (const l of did.lines) {
      if (l.before === null) await api.trayRemove(l.id);
      else await api.traySetMinutes(l.id, l.before);
    }
  } else if (did.made) {
    await api.deleteEntry(did.entry.id);
  } else if (minutes > 0) {
    await api.addEntryMinutes(did.entry.id, -minutes);
  }
}

/** Undo the undo. */
export async function redoLogged(did: Logged, minutes: number): Promise<void> {
  if (did.lines.length > 0) {
    for (const l of did.lines) {
      if (l.before === null) await api.trayRestore(l.id);
      else await api.traySetMinutes(l.id, l.minutes);
    }
  } else if (did.made) {
    await api.restoreEntry(did.entry.id);
  } else if (minutes > 0) {
    await api.addEntryMinutes(did.entry.id, minutes);
  }
}

/** The row to light up: the ticket's line, else the entry. */
export const loggedRow = (did: Logged): string => did.lines[did.lines.length - 1]?.id ?? did.entry.id;
