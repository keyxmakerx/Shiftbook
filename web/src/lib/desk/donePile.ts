// The Done today pile: tickets ticked done today gather in it by themselves.
import { onArchive } from '../canvasView';
import type { MenuSpec } from '../menu.svelte';
import { app, savePref, setView } from '../store.svelte';
import { putAway } from './archive';
import type { Desk } from './desk.svelte';

/** Dropped at a new spot, or on the Archive to put away everything in it. */
export async function pileMove(desk: Desk, x: number, y: number, at: { cx: number; cy: number }) {
  desk.overArchive = false;
  desk.dragging = false;
  if (onArchive(at.cx, at.cy)) return putAway(desk, desk.pileCards);
  if (desk.donePile) desk.donePile = { ...desk.donePile, x, y };
  if (await savePile(x, y)) await desk.load();
}

/** Save where the pile sits. */
export async function savePile(x: number, y: number): Promise<boolean> {
  return !!(await savePref('desk.done_pile', `${Math.round(x)} ${Math.round(y)}`));
}

export function pileMenu(desk: Desk): MenuSpec {
  return {
    sections: [
      {
        head: `Done today · ${desk.donePile?.count ?? 0}`,
        items: [
          { label: desk.fanned ? 'Put them back in the pile' : 'Fan them out', icon: 'open', act: () => (desk.fanned = !desk.fanned) },
          {
            label: 'See all done tickets',
            icon: 'tray',
            act: () => {
              app.itemsTab = 'done';
              setView('items');
            },
          },
          { label: 'Archive them', icon: 'archive', act: () => void putAway(desk, desk.pileCards) },
        ],
      },
    ],
  };
}
