// The cabinet of drawers: filing cards off the Desk, archiving them, and folders.
import { api, type CanvasCard as Card, type CanvasStack } from '../api';
import type { MenuItem } from '../menu.svelte';
import { attempt, refresh } from '../store.svelte';
import { toast } from '../toast.svelte';
import { ARCHIVE, canPutAway, refsOf } from '../putAway';
import { keyOf, refOf, titleOf } from './refs';
import { giveProject } from './projects';
import type { Desk } from './desk.svelte';

/** "File in a drawer" for a card's or a pile's menu: one row whose drawers open in place
 *  (the daily-use review, 10 Nov). `without` leaves a drawer out (the Archive, when the menu
 *  has its own Archive row). */
export function fileItem(desk: Desk, file: (key: string) => void, without?: string): MenuItem[] {
  const list = desk.drawers.filter((d) => d.key !== without);
  if (!list.length) return [];
  return [
    {
      label: 'File in a drawer',
      icon: 'folder',
      sub: [{ choices: list.map((d) => ({ label: d.name, color: d.color, checked: false, act: () => file(d.key) })) }],
    },
  ];
}

/** File cards (one, a selection or a pile) in a drawer. A project's drawer also gives
 *  them the project. One Undo puts everything back. */
export async function fileThese(desk: Desk, list: Card[], key: string, pile?: CanvasStack) {
  if (!list.length) return;
  if (key === ARCHIVE && !pile) return putAway(desk, list);
  const was = list.map((c) => ({ ref: refOf(c), x: c.x, y: c.y }));
  const ok = pile
    ? await attempt(() => api.canvasFileStack(pile.id, key).then(() => true))
    : await attempt(async () => {
        for (const c of list) await api.canvasFile(refOf(c), key);
        return true;
      });
  if (!ok) return;
  const projectId = key.startsWith('project:') ? key.slice('project:'.length) : null;
  const undoProject = projectId ? await giveProject(list, projectId) : [];
  desk.selected = new Set();
  if (desk.fanned === pile?.id) desk.fanned = null;
  if (projectId) await refresh();
  await desk.load();
  const name = desk.drawers.find((d) => d.key === key)?.name ?? 'the drawer';
  toast(`Filed ${list.length === 1 ? 'it' : `${list.length} cards`} in ${name}`, 'Undo', () =>
    void (async () => {
      for (const w of was) await attempt(() => api.canvasUnfile(w.ref, w.x, w.y));
      for (const u of undoProject) await attempt(u);
      await refresh();
      await desk.load();
    })(),
  );
}

/** Put cards away in the Archive drawer: off the Desk, everything kept. Entry cards take
 *  their other days of the same work with them. One Undo puts them all back. */
export async function putAway(desk: Desk, list: Card[]) {
  const was = list.flatMap((c) => refsOf(c).map((ref) => ({ ref, x: c.x, y: c.y })));
  if (!was.length) return;
  if (!(await attempt(() => api.canvasFileMany(was.map((w) => w.ref), ARCHIVE).then(() => true)))) return;
  desk.selected = new Set();
  desk.tidying = false;
  await desk.load();
  const what = list.length === 1 ? `“${titleOf(list[0])}”` : `${list.length} cards`;
  toast(`Archived ${what}. Hours and tickets are kept; find them in the Archive drawer.`, 'Undo', () =>
    void (async () => {
      for (const w of was) await attempt(() => api.canvasUnfile(w.ref, w.x, w.y));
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

export async function addFolder(desk: Desk, name: string) {
  if (await attempt(() => api.canvasFolderSave(null, name))) await desk.load();
}

export async function renameFolder(desk: Desk, key: string, name: string) {
  if (await attempt(() => api.canvasFolderSave(key.slice('folder:'.length), name))) await desk.load();
}

export async function removeFolder(desk: Desk, key: string) {
  const id = key.slice('folder:'.length);
  const name = desk.drawers.find((d) => d.key === key)?.name ?? 'the folder';
  if (!(await attempt(() => api.canvasFolderRemove(id, true).then(() => true)))) return;
  desk.openDrawer = null;
  await desk.load();
  toast(`Removed ${name}. Its cards are back on the Desk.`, 'Undo', () => {
    void attempt(() => api.canvasFolderRemove(id, false)).then(desk.load);
  });
}
