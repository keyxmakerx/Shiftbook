// The Archive: putting cards away off the Desk, and bringing them back.
import { api, type CanvasCard as Card } from '../api';
import type { MenuItem } from '../menu.svelte';
import { attempt } from '../store.svelte';
import { toast } from '../toast.svelte';
import { canPutAway, refsOf } from '../putAway';
import { keyOf, titleOf } from './refs';
import type { Desk } from './desk.svelte';

/** Put cards away in the Archive: off the Desk, everything kept. Entry cards take their other
 *  days of the same work with them. One Undo puts them all back. */
export async function putAway(desk: Desk, list: Card[]) {
  // Undo gives a card nobody had moved no spot, so it goes back in the Done today pile or
  // wherever the Desk had put it. The other days of the same work show in the card's own spot.
  const was = list.flatMap((c) => refsOf(c).map((ref) => ({ ref, at: c.placed && ref.id === c.id ? { x: c.x, y: c.y } : null })));
  if (!was.length) return;
  if (!(await attempt(() => api.canvasArchive(was.map((w) => w.ref)).then(() => true)))) return;
  desk.selected = new Set();
  desk.tidying = false;
  await desk.load();
  const what = list.length === 1 ? `“${titleOf(list[0]!)}”` : `${list.length} cards`;
  toast(`Archived ${what}. Hours and tickets are kept; find them in the Archive.`, 'Undo', () =>
    void (async () => {
      for (const w of was) await attempt(() => api.canvasUnarchive(w.ref, w.at));
      await desk.load();
    })(),
  );
}

/** The "Archive" row for a card's menu (entries and done tickets; notes have their own). */
export function archiveItem(desk: Desk, card: Card): MenuItem[] {
  if (!canPutAway(card)) return [];
  const list = desk.selected.has(keyOf(card)) ? desk.cards.filter((c) => desk.selected.has(keyOf(c)) && canPutAway(c)) : [card];
  const label = list.length > 1 ? `Archive ${list.length} cards` : 'Archive';
  return [{ label, icon: 'archive', act: () => void putAway(desk, list) }];
}
