// Moving cards: dragging, dropping, lining up, and doing something to several at once.
import { api, type CanvasCard as Card, type CardRef } from '../api';
import { areaAt, cardUnder, drawerAt, LINE_UP_PX, lineUp, lineUpWith } from '../canvasView';
import { mergeEntries } from '../entryActions';
import { applyTray } from '../trayActions';
import { attempt } from '../store.svelte';
import { responseButton } from '../responses';
import { toast } from '../toast.svelte';
import { keyOf, refOf } from './refs';
import { setProject } from './projects';
import { fileThese } from './drawers';
import type { Desk } from './desk.svelte';

/** Tick several tickets done at once (a pile's, or the selected ones), with one Undo. */
export async function closeTickets(desk: Desk, list: Card[]) {
  const items = list.flatMap((c) => (c.tray && !c.tray.item.done ? [c.tray.item] : []));
  if (!items.length) return;
  const set = async (done: boolean) => {
    const day = await attempt(async () => {
      let last;
      for (const i of items) last = await api.traySetDone(i.id, done);
      return last;
    });
    await applyTray(day);
    await desk.load();
    return !!day;
  };
  if (!(await set(true))) return;
  desk.selected = new Set();
  toast(
    items.length === 1 ? `${items[0]!.ticket} is done` : `${items.length} tickets done`,
    'Undo',
    () => void set(false),
    null,
    items.length === 1 ? responseButton(items[0]!.ticket) : null,
  );
}

/** "Merge these two": the pair is read before the selection clears (it is worked out from it). */
export function mergePicked(desk: Desk) {
  const pair = desk.pickedPair;
  if (!pair) return;
  desk.selected = new Set();
  void mergeEntries(pair[0], pair[1]);
}

/** Drop targets for a card: other cards showing, and piles (by their top card). */
function dropTarget(desk: Desk, card: Card, x: number, y: number): { ref: CardRef; x: number; y: number; key: string } | null {
  // The Done today pile only takes tickets as they're ticked done, not dropped cards.
  const targets = [
    ...desk.piles.filter((st) => !st.done).map((st) => {
      const top = desk.pileMembers(st.id).at(-1)!;
      return { ref: refOf(top), x: st.x, y: st.y, key: `pile:${st.id}` };
    }),
    ...desk.shown.filter((c) => keyOf(c) !== keyOf(card) && !(card.stack && c.stack === card.stack) && c.stack !== 'done').map((c) => {
      const p = desk.pos(c);
      return { ref: refOf(c), x: p.x, y: p.y, key: keyOf(c) };
    }),
  ];
  const i = cardUnder(targets, x, y);
  return i >= 0 ? targets[i]! : null;
}

export function cardDragging(desk: Desk, card: Card, dx: number, dy: number, at: { cx: number; cy: number }) {
  desk.dragging = true;
  if (desk.selected.has(keyOf(card)) && desk.selected.size > 1) desk.groupDrag = { key: keyOf(card), dx, dy };
  else desk.liveDrag = { key: keyOf(card), dx, dy };
  desk.hoverDrawer = drawerAt(at.cx, at.cy);
  const p = desk.pos(card);
  desk.hoverCard = desk.hoverDrawer || desk.groupDrag || desk.liningUp ? null : (dropTarget(desk, card, p.x + dx, p.y + dy)?.key ?? null);
}

/** Shift + drag a card (round 15): it pulls into line with the other cards showing, the
 *  piles, and the inside of drawn boxes, with guide lines like a drawing app's. */
export function lineUpCard(desk: Desk, card: Card, x: number, y: number, on: boolean): { x: number; y: number } {
  desk.liningUp = on && desk.mode === 'free';
  if (!desk.liningUp) {
    desk.guides = [];
    return { x, y };
  }
  const moving = desk.selected.has(keyOf(card)) ? desk.selected : new Set([keyOf(card)]);
  const others = [
    ...desk.shown.filter((c) => !c.stack && !moving.has(keyOf(c))).map((c) => ({ x: c.x, y: c.y })),
    ...desk.piles.filter((st) => st.id !== card.stack).map((st) => ({ x: st.x, y: st.y })),
  ];
  const lined = lineUpWith(x, y, others, desk.boxes.filter((b) => !b.collapsed), LINE_UP_PX / desk.view.zoom);
  desk.guides = lined.guides;
  return { x: lined.x, y: lined.y };
}

export async function move(desk: Desk, card: Card, x: number, y: number, at?: { cx: number; cy: number }) {
  const from = desk.pos(card);
  const dx = x - from.x;
  const dy = y - from.y;
  const grouped = !!desk.groupDrag;
  const lined = desk.liningUp;
  desk.groupDrag = null;
  desk.liveDrag = null;
  desk.hoverCard = null;
  desk.liningUp = false;
  desk.guides = [];
  // A selected card brings the rest of the selection along.
  const group = desk.selected.has(keyOf(card)) ? desk.cards.filter((c) => c !== card && desk.selected.has(keyOf(c))) : [];
  // Dropped on a drawer: filed (with the rest of the selection).
  const drawer = at ? drawerAt(at.cx, at.cy) : null;
  desk.hoverDrawer = null;
  desk.dragging = false;
  if (drawer) return fileThese(desk, [card, ...group], drawer);
  // Dropped on another card or a pile: they pile up.
  // Lining up never piles: the card lands beside the others, in line.
  const target = grouped || lined ? null : dropTarget(desk, card, x, y);
  if (target) {
    if (!(await attempt(() => api.canvasStack(refOf(card), target.ref, target.x, target.y).then(() => true)))) return;
    await desk.load();
    toast('Piled up. Click the pile to fan it out; drag a card away to take it off.');
    return;
  }
  await place(desk, card, x, y);
  for (const c of group) await place(desk, c, c.x + dx, c.y + dy);
  // A card dragged out of a fanned pile is off it now.
  if (card.stack) await desk.load();
}

export async function place(desk: Desk, card: Card, x: number, y: number) {
  const top = Math.max(0, ...desk.cards.map((c) => c.z)) + 1;
  const before = { x: card.x, y: card.y };
  desk.cards = desk.cards.map((c) => (keyOf(c) === keyOf(card) ? { ...c, x, y, z: top, placed: true } : c));
  await attempt(() => api.canvasMove(card.kind, card.id, x, y));
  // Into a project's area gives the card that project; out of its own area takes it away.
  // Labelled boxes only group cards.
  const toProject = desk.boxes[areaAt(desk.boxes, x, y)]?.projectId ?? null;
  const fromProject = desk.boxes[areaAt(desk.boxes, before.x, before.y)]?.projectId ?? null;
  if (toProject === fromProject) return;
  const current = card.entry ? card.entry.projectId : card.note ? card.note.projectId : undefined;
  if (current === undefined) return;
  if (toProject && toProject !== current) await setProject(desk, card, toProject);
  else if (!toProject && fromProject && current === fromProject) await setProject(desk, card, null);
}

/** The Line up buttons (round 15): the selected cards in a row, a column or a grid, evenly
 *  spaced from their top left. One Undo puts them all back. */
export async function lineUpSelected(desk: Desk, how: 'row' | 'column' | 'grid') {
  const picked = desk.cards.filter((c) => desk.selected.has(keyOf(c)) && !c.stack);
  if (picked.length < 2) return;
  const before = picked.map((c) => ({ key: keyOf(c), x: c.x, y: c.y }));
  const spots = lineUp(picked, how);
  for (const [i, c] of picked.entries()) await place(desk, c, Math.round(spots[i]!.x), Math.round(spots[i]!.y));
  const word = how === 'row' ? 'in a row' : how === 'column' ? 'in a column' : 'in a grid';
  toast(`Lined up ${picked.length} cards ${word}`, 'Undo', () =>
    void (async () => {
      for (const b of before) {
        const c = desk.cards.find((k) => keyOf(k) === b.key);
        if (c) await place(desk, c, b.x, b.y);
      }
    })(),
  );
}
