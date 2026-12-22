// The timer was taken out in round 24. One that was paused by locking before the update may
// still hold time, so that time is offered once: add it or drop it. Nothing is added without
// a click, and it stays on offer until one of the two is picked.
import { api } from './api';
import type { Entry, TimerOffer } from './api';
import { fmtMinutes } from './format';
import { app, attempt, flashEntry, refresh } from './store.svelte';
import { toast } from './toast.svelte';

export const held = $state({
  now: null as { entryId: string; title: string; offer: TimerOffer } | null,
});

function titleOf(e: Entry): string {
  return e.description.trim() || e.tickets.map((t) => t.number).join(', ') || 'this entry';
}

/** After unlock: find time an old timer was still holding. */
export async function findHeldTime(): Promise<void> {
  const paused = app.prefs?.pausedTimer;
  if (!paused || held.now) return;
  // An error here (the entry was deleted, say) leaves the setting alone, to look again next time.
  const entry = await api.getEntry(paused.entryId).catch(() => null);
  const offer = await api.timerOffer(paused.seconds, paused.quiet).catch(() => null);
  if (!entry || !offer) return;
  if (offer.minutes === 0) await forget();
  else held.now = { entryId: entry.id, title: titleOf(entry), offer };
}

/** Add the chosen minutes to the entry; 0 drops them. */
export async function settleHeldTime(minutes: number): Promise<void> {
  const it = held.now;
  if (!it) return;
  if (minutes > 0) {
    const updated = await attempt(() => api.addEntryMinutes(it.entryId, minutes));
    if (!updated) return;
    toast(`Added ${fmtMinutes(minutes)} to “${it.title}”.`);
    flashEntry(updated.id);
  }
  // Off the screen before anything else can fail, so the time can't be added twice.
  held.now = null;
  await forget();
  await refresh();
}

async function forget(): Promise<void> {
  const p = await attempt(() => api.savePref('timer.paused', ''));
  if (p) app.prefs = p;
}
