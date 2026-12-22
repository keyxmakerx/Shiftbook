// The Desk's menus: a card's own rows, the View menu, and the menu on empty paper.
import { tick } from 'svelte';
import { api, type CanvasCard as Card, type TrayItem } from '../api';
import { toCanvas } from '../canvasView';
import { openMenu, type MenuItem, type MenuSpec } from '../menu.svelte';
import { newProjectChoice } from '../newProject';
import { openBoard } from '../boards.svelte';
import { closePanel, openNotepad } from '../panel.svelte';
import { app, attempt, refresh } from '../store.svelte';
import { toast } from '../toast.svelte';
import { ARCHIVE } from '../putAway';
import { ticketChoices } from '../putOnTicket';
import { fit } from './view';
import { toggleTimeline } from './timeline';
import { keyOf } from './refs';
import { tidy } from './piles';
import { archiveItem, fileItem, fileThese } from './drawers';
import { addArea } from './boxes';
import { startJot } from './jots';
import type { Desk } from './desk.svelte';

/** The Desk's own rows for a card's menu: file it in a drawer, archive it. A card has one
 *  Archive (the daily-use review, 10 Nov): its own row where it has one (entries, done tickets
 *  and notes), and then the Archive drawer isn't offered under "File in a drawer" as well. */
export const cardExtra = (desk: Desk, card: Card) => (): MenuItem[] => {
  const archive = archiveItem(desk, card);
  const list = desk.selected.has(keyOf(card)) ? desk.cards.filter((c) => desk.selected.has(keyOf(c))) : [card];
  const ownArchive = archive.length > 0 || card.kind === 'note';
  return [
    ...putOnTicketItem(desk, card),
    ...fileItem(desk, (key) => void fileThese(desk, list, key), ownArchive ? ARCHIVE : undefined),
    ...archive,
  ];
};

/** "Put on a ticket ▸" for a jot, daily or meeting note (one card per ticket, 18 Nov): its
 *  words go into the ticket's notepad and the note card leaves the Desk. */
function putOnTicketItem(desk: Desk, card: Card): MenuItem[] {
  const note = card.note;
  if (!note || note.kind === 'page' || note.kind === 'mop') return [];
  const choices = ticketChoices(card, desk.cards, desk.links);
  if (!choices.length) return [];
  return [
    {
      label: 'Put on a ticket',
      icon: 'ticket',
      sub: [
        {
          choices: choices.map((c) => ({
            label: c.tray!.item.ticket,
            color: null,
            checked: false,
            act: () => void putOnTicket(desk, note, c.tray!.item, keyOf(c)),
          })),
        },
      ],
    },
  ];
}

async function putOnTicket(desk: Desk, note: NonNullable<Card['note']>, item: TrayItem, ticketKey: string) {
  const had = item.note ?? '';
  closePanel();
  const day = await attempt(() => api.noteToTicket(note.id, item.id));
  if (!day) return;
  await refresh();
  await desk.load();
  // The ticket's notepad opens under its card, so it's plain where the words went.
  openNotepad(ticketKey, 'card');
  toast(
    `Put “${note.title}” in ${item.ticket}'s notepad`,
    'Undo',
    () => {
      // An open notepad keeps its own draft: fold it away so it can't save the words back.
      closePanel();
      void attempt(async () => {
        await api.traySetNote(item.id, had);
        await api.setNoteArchived(note.id, false);
      })
        .then(refresh)
        .then(desk.load);
    },
    () => void attempt(() => api.noteToTicket(note.id, item.id)).then(refresh).then(desk.load),
  );
}

/** The tools bar's View menu: the timeline, all link lines, Boards, and the two ways to tidy up. */
export function viewMenu(desk: Desk, e: MouseEvent) {
  const free = desk.mode === 'free';
  openMenu(e.currentTarget as HTMLElement, {
    sections: [
      {
        head: 'View',
        items: [
          { label: free ? 'Timeline' : 'Back to my layout', icon: 'calendar', act: () => void toggleTimeline(desk) },
          { label: 'Show all link lines', icon: 'link', checked: desk.showLinks, act: () => (desk.showLinks = !desk.showLinks) },
          { label: 'Boards', icon: 'expand', act: () => openBoard('desk') },
        ],
      },
      ...(free
        ? [
            {
              head: 'Tidy up',
              items: [
                { label: 'Tidy into stacks', icon: 'box' as const, act: () => void tidy(desk) },
                { label: 'Clear old cards…', icon: 'archive' as const, act: () => openTidy(desk) },
              ],
            },
          ]
        : []),
    ],
  });
}

export async function emptyMenu(desk: Desk, e: MouseEvent) {
  e.preventDefault();
  const { sx, sy } = desk.boardPoint(e);
  desk.anchorAt = { x: sx, y: sy };
  await tick();
  if (!desk.menuAnchor) return;
  const at = toCanvas(desk.view, sx, sy);
  const without = app.projects.filter((p) => !p.archived && !desk.areas.some((a) => a.projectId === p.id));
  const sections: MenuSpec['sections'] = [
    {
      head: 'The Desk',
      items: [
        { label: 'New jot here', icon: 'note', act: () => startJot(desk, sx, sy) },
        { label: 'Fit', icon: 'open', act: () => fit(desk) },
        { label: desk.mode === 'free' ? 'Timeline' : 'Back to my layout', icon: 'calendar', act: () => void toggleTimeline(desk) },
        { label: 'Show all link lines', icon: 'link', checked: desk.showLinks, act: () => (desk.showLinks = !desk.showLinks) },
        ...(desk.mode === 'free'
          ? [{ label: 'Draw a box (or Shift + drag)', icon: 'folder' as const, act: () => (desk.tool = 'box') }]
          : []),
      ],
    },
  ];
  if (desk.mode === 'free') {
    const here = (id: string) => void addArea(desk, id, Math.round(at.x), Math.round(at.y));
    sections.push({
      head: 'Project area here',
      choices: [...without.map((p) => ({ label: p.name, color: p.color, checked: false, act: () => here(p.id) })), newProjectChoice(here)],
    });
  }
  openMenu(desk.menuAnchor, { sections });
}

function openTidy(desk: Desk) {
  desk.tidyChoice = desk.picked.length ? 'picked' : 'today';
  desk.tidying = !desk.tidying;
}
