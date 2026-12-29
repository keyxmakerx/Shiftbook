// Jots on empty paper, and pasting anywhere on the Desk (round 15).
import { api, type CardKind } from '../api';
import { toCanvas } from '../canvasView';
import { menuOpen } from '../menu.svelte';
import { applyTray } from '../trayActions';
import { app, attempt } from '../store.svelte';
import { toast } from '../toast.svelte';
import type { Desk } from './desk.svelte';

export function startJot(desk: Desk, sx: number, sy: number) {
  const at = toCanvas(desk.view, sx, sy);
  desk.jot = { x: Math.round(at.x), y: Math.round(at.y), text: '' };
}

export async function saveJot(desk: Desk) {
  const draft = desk.jot;
  desk.jot = null;
  if (!draft || !draft.text.trim()) return;
  const note = await attempt(() => api.createNote({ kind: 'jot', title: '', body: draft.text, projectId: null, tags: '' }));
  if (!note) {
    // Not saved: the words go back on the paper.
    desk.jot ??= draft;
    return;
  }
  await attempt(() => api.canvasMove('note' as CardKind, note.id, draft.x, draft.y));
  await desk.load();
  // Undo takes it away again (round 21: Esc keeps a jot that has words in it).
  toast(
    'Kept your jot. It’s in Notes too.',
    'Undo',
    () => void attempt(() => api.setNoteDeleted(note.id, true)).then(desk.load),
    () => void attempt(() => api.setNoteDeleted(note.id, false)).then(desk.load),
  );
}

// Ctrl+V while nothing is being typed in: only tickets → the Tickets tray, asking the time
// so far; anything else → a jot where the pointer is. Which is which: crates/core.
export async function pasteOnDesk(desk: Desk, e: ClipboardEvent) {
  if (!desk.board || app.captureOpen || menuOpen() || desk.jot || desk.drawn) return;
  const target = e.target as HTMLElement | null;
  if (target?.closest('input, textarea, select, [contenteditable="true"], [role="dialog"]')) return;
  const text = e.clipboardData?.getData('text/plain') ?? '';
  if (!text.trim()) return;
  e.preventDefault();
  const spot = desk.pointer.over ? desk.pointer : { sx: desk.board.clientWidth / 2, sy: desk.board.clientHeight / 3 };
  const tickets = await attempt(() => api.pastedTickets(text));
  if (tickets === undefined) return;
  if (tickets) {
    const before = new Set(app.tray?.date === app.today ? app.tray.items.map((i) => i.id) : []);
    const day = await attempt(() => api.trayAdd(app.today, tickets.join('\n')));
    if (!day) return;
    const added = day.items.filter((i) => !before.has(i.id) && tickets.includes(i.ticket)).map((i) => i.id);
    await applyTray(day);
    await desk.load();
    if (added.length) desk.pasted = { sx: Math.min(spot.sx, desk.board.clientWidth - 320), sy: Math.min(spot.sy, desk.board.clientHeight - 150), ids: added };
    else toast(tickets.length === 1 ? `${tickets[0]} is already on today's list.` : 'Those tickets are already on today\'s list.');
    return;
  }
  const at = toCanvas(desk.view, spot.sx, spot.sy);
  const note = await attempt(() => api.createNote({ kind: 'jot', title: '', body: text.trim(), projectId: null, tags: '' }));
  if (!note) return;
  await attempt(() => api.canvasMove('note' as CardKind, note.id, Math.round(at.x), Math.round(at.y)));
  await desk.load();
  toast('Pasted as a jot. It’s in Notes too.', 'Undo', () => {
    void attempt(() => api.setNoteDeleted(note.id, true)).then(desk.load);
  }, () => void attempt(() => api.setNoteDeleted(note.id, false)).then(desk.load));
}

export async function pastedTime(desk: Desk, minutes: number) {
  const items = desk.pastedItems;
  desk.pasted = null;
  for (const item of items) {
    if (item.minutes !== minutes) await applyTray(await attempt(() => api.traySetMinutes(item.id, minutes)));
  }
}
