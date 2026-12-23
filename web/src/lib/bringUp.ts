// "Come back on…" (round 25): pick a day, and the thing comes back then, in the bell and first
// in "Where was I?". It was Follow up (rounds 11 and 15) and Snooze (round 21). A still-open
// ticket has one day however many cards it is on, and until then it waits out of "Still open
// from before"; an entry or a note keeps its own. Which days are offered, and where a day off
// moves to, are rules in crates/core/src/nextup.rs; the store keeps the offered days for today
// and each thing's day (app.followUps).
import { api } from './api';
import type { ComeBackKind } from './api';
import { refreshBell } from './bell.svelte';
import { askDay } from './dayPrompt.svelte';
import { addDays, dayMonth, daysBetween, longDay, weekdayLong, weekdayShort } from './format';
import type { MenuItem, MenuSection } from './menu.svelte';
import { refreshPins } from './pins.svelte';
import { app, attempt, refreshDay } from './store.svelte';
import { toast } from './toast.svelte';

/** The day a thing comes back, if it has one. A ticket goes by its number. */
export function comeBackDay(kind: ComeBackKind, id: string): string | null {
  return app.followUps[`${kind}:${kind === 'ticket' ? id.toUpperCase() : id}`] ?? null;
}

async function changed(kind: ComeBackKind): Promise<void> {
  // A ticket leaves the still-open list, or is back in it.
  const day = kind === 'ticket' || kind === 'tray' ? attempt(refreshDay) : null;
  await Promise.all([refreshBell(), refreshPins(), day]);
}

/** Have it come back on `on`, or on the next work day without it. */
export async function bringUp(kind: ComeBackKind, id: string, title: string, on?: string): Promise<void> {
  const was = comeBackDay(kind, id);
  const day = await attempt(() => api.bringUp(app.today, kind, id, title || 'Untitled', on));
  if (!day) return;
  await changed(kind);
  const when = day === app.today ? 'later today' : `on ${longDay(day)}`;
  toast(
    kind === 'ticket' ? `${id} comes back ${when}. It still counts as open.` : `Comes back ${when}`,
    'Undo',
    () => void undo(kind, id, title, was),
  );
}

async function undo(kind: ComeBackKind, id: string, title: string, was: string | null): Promise<void> {
  const ok = await attempt(() =>
    (was ? api.bringUp(app.today, kind, id, title || 'Untitled', was < app.today ? app.today : was) : api.clearFollowUp(kind, id)).then(() => true),
  );
  if (ok) await changed(kind);
}

/** Take its day away: a ticket that was waiting is back in the list now. */
export async function clearFollowUp(kind: ComeBackKind, id: string, title: string): Promise<void> {
  const was = comeBackDay(kind, id);
  if (!(await attempt(() => api.clearFollowUp(kind, id).then(() => true)))) return;
  await changed(kind);
  toast(kind === 'ticket' ? `${id} is with your open tickets, with no day` : 'No day to come back now', 'Undo', () => void undo(kind, id, title, was));
}

/** A short name for an offered day: Tomorrow, a weekday within the week, or "Mon 2 November". */
export function dayChoiceLabel(day: string, today: string): string {
  const ahead = daysBetween(today, day);
  if (ahead === 0) return 'Later today';
  if (ahead === 1) return 'Tomorrow';
  if (ahead > 0 && ahead < 7) return weekdayLong(day);
  return `${weekdayShort(day)} ${dayMonth(day)}`;
}

/** "later today", "tomorrow", "on Thursday", or "since Thu 22 October" once past. */
export function followWords(day: string, today: string): string {
  if (day < today) return `since ${weekdayShort(day)} ${dayMonth(day)}`;
  const label = dayChoiceLabel(day, today);
  return daysBetween(today, day) <= 1 ? label.toLowerCase() : `on ${label}`;
}

/** "Comes back tomorrow", or "Back since Thu 22 October". */
export function comeBackWords(day: string, today: string): string {
  return `${day < today ? 'Back' : 'Comes back'} ${followWords(day, today)}`;
}

/** Ask for any later day. */
async function pickDay(kind: ComeBackKind, id: string, title: string): Promise<void> {
  const day = await askDay('Come back on…', addDays(app.today, 1));
  if (day) await bringUp(kind, id, title, day);
}

/**
 * The "Come back on…" section of a menu: Later today, the next work day, in 3 days, next week,
 * Pick a day, and No day when it has one. The day it has is ticked.
 */
export function bringUpSection(kind: ComeBackKind, id: string, title: string): MenuSection {
  const current = comeBackDay(kind, id);
  const next = app.bringUpDays[0] ?? addDays(app.today, 1);
  // One row to a day: the next work day can be three days off (a Friday).
  const days = new Map<string, string>([
    [app.today, 'Later today'],
    [next, dayChoiceLabel(next, app.today)],
  ]);
  for (const [ahead, label] of [
    [3, 'In 3 days'],
    [7, 'Next week'],
  ] as const) {
    const day = addDays(app.today, ahead);
    if (!days.has(day)) days.set(day, label);
  }
  if (current && current > app.today && !days.has(current)) days.set(current, dayChoiceLabel(current, app.today));
  const choices = [...days].map(([day, label]) => ({
    label,
    color: null,
    checked: current === day,
    act: () => void bringUp(kind, id, title, day),
  }));
  choices.push({ label: 'Pick a day…', color: null, checked: false, act: () => void pickDay(kind, id, title) });
  if (current) {
    const waiting = kind === 'ticket' && current > app.today;
    choices.push({ label: waiting ? 'Bring it back now' : 'No day', color: null, checked: false, act: () => void clearFollowUp(kind, id, title) });
  }
  return { head: 'Come back on…', choices };
}

/** "Come back on…" as one row of a menu that opens its days in place, with its day in grey. */
export function followUpItem(kind: ComeBackKind, id: string, title: string): MenuItem {
  const current = comeBackDay(kind, id);
  const { choices } = bringUpSection(kind, id, title);
  return {
    label: 'Come back on…',
    icon: 'calendar',
    ...(current ? { value: current < app.today ? followWords(current, app.today) : dayChoiceLabel(current, app.today) } : {}),
    sub: [{ choices }],
  };
}
