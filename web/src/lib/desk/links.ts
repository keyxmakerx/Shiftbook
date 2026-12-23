// Links between cards: where a line runs, when it shows, and drawing or removing one.
import { tick } from 'svelte';
import { api, type CanvasCard as Card, type CanvasLink } from '../api';
import { linkCurve } from '../canvasView';
import { openMenu } from '../menu.svelte';
import { attempt, refresh } from '../store.svelte';
import { toast } from '../toast.svelte';
import { keyOf, refOf, titleOf } from './refs';
import type { Desk } from './desk.svelte';

/** What `desk.pointed` holds while the Done today pile is pointed at. */
const PILE = 'pile';

export function linkLine(desk: Desk, l: CanvasLink) {
  const a = desk.cardRects.get(keyOf(l.a));
  const b = desk.cardRects.get(keyOf(l.b));
  // Two cards in the Done today pile need no line.
  if (!a || !b || (a.x === b.x && a.y === b.y)) return null;
  return linkCurve(a, b);
}

export function pointAt(desk: Desk, e: Event) {
  const t = e.target instanceof Element ? e.target : null;
  // Moving from a card onto one of its lines keeps them showing, so a line can be clicked.
  if (t?.closest('.links')) return;
  const c = t?.closest('[data-card]')?.getAttribute('data-card');
  const next = c ?? (t?.closest('[data-pile]') ? PILE : null);
  if (next !== desk.pointed) desk.pointed = next;
}

/** The card (or pile) pointed at is at one end of this link. */
export function lit(desk: Desk, l: CanvasLink): boolean {
  if (!desk.pointed) return false;
  const ends = [l.a, l.b].map((r) => desk.cards.find((c) => c.kind === r.kind && c.id === r.id));
  return ends.some((c) => c && (keyOf(c) === desk.pointed || (c.donePile && !desk.fanned && desk.pointed === PILE)));
}

export function why(l: CanvasLink): string {
  if (l.drawn || !l.reason) return 'Linked by you';
  return l.reason.kind === 'ticket' ? `Both mention ${l.reason.text}` : `Both say “${l.reason.text}”`;
}

export async function linkMenu(desk: Desk, l: CanvasLink, e: MouseEvent) {
  e.preventDefault();
  e.stopPropagation();
  const { sx, sy } = desk.boardPoint(e);
  desk.anchorAt = { x: sx, y: sy };
  await tick();
  if (!desk.menuAnchor) return;
  openMenu(desk.menuAnchor, {
    sections: [
      {
        head: why(l),
        items: [
          {
            label: 'Remove this link',
            icon: 'x',
            danger: true,
            act: () =>
              void attempt(() => (l.drawn ? api.canvasLinkReset(l.a, l.b) : api.canvasLink(l.a, l.b, false)).then(() => true)).then(
                async (ok) => {
                  if (!ok) return;
                  await desk.load();
                  toast('Link removed', 'Undo', () => {
                    void attempt(() => (l.drawn ? api.canvasLink(l.a, l.b, true) : api.canvasLinkReset(l.a, l.b))).then(desk.load);
                  });
                },
              ),
          },
        ],
      },
    ],
  });
}

/** Start picking the entry a ticket card goes on. */
export function startAddTicket(desk: Desk, card: Card) {
  desk.linkMode = 'ticket';
  desk.linkFrom = card;
}

/** Add the ticket on `from` (a Tickets-tray card) to the entry on `card`. The ticket keeps
 * its own time in the tray; on the Desk it folds into the entry's tickets strip, and ticking
 * it done ticks it on both. */
async function addTicketTo(desk: Desk, from: Card, card: Card) {
  const number = from.tray?.item.ticket;
  const entry = card.entry;
  if (!number) return;
  if (!entry || entry.isTray) {
    toast(
      entry ? 'That card is the day’s Tickets total. Pick one of your own entries.' : 'A ticket can only go on an entry. Pick an entry card.',
    );
    return;
  }
  const before = new Set(entry.tickets.map((t) => t.id));
  const updated = await attempt(() => api.addEntryTickets(entry.id, number));
  if (!updated) return;
  const added = updated.tickets.filter((t) => !before.has(t.id));
  if (!added.length) {
    toast(`${number} is already on “${entry.description}”.`);
    return;
  }
  await refresh();
  await desk.load();
  toast(`Added ${number} to “${entry.description}”`, 'Undo', () => {
    void attempt(() => Promise.all(added.map((t) => api.removeTicket(t.id))))
      .then(refresh)
      .then(desk.load);
  });
}

export async function pickLinkEnd(desk: Desk, card: Card) {
  const from = desk.linkFrom;
  const kind = desk.linkMode;
  desk.linkFrom = null;
  desk.linkMode = 'line';
  if (!from || keyOf(from) === keyOf(card)) return;
  if (kind === 'ticket') return addTicketTo(desk, from, card);
  if (!(await attempt(() => api.canvasLink(refOf(from), refOf(card), true).then(() => true)))) return;
  await desk.load();
  toast(`Linked “${titleOf(from)}” and “${titleOf(card)}”`, 'Undo', () => {
    void attempt(() => api.canvasLinkReset(refOf(from), refOf(card))).then(desk.load);
  });
}
