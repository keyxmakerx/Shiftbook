// Piles: moving, naming and taking them apart, and Tidy into stacks.
import { api, type CanvasStack } from '../api';
import { drawerAt } from '../canvasView';
import type { MenuSpec } from '../menu.svelte';
import { app, attempt, savePref, setView } from '../store.svelte';
import { toast } from '../toast.svelte';
import { closeTickets } from './cards';
import { fileItem, fileThese } from './drawers';
import type { Desk } from './desk.svelte';

export async function pileMove(desk: Desk, st: CanvasStack, x: number, y: number, at: { cx: number; cy: number }) {
  const drawer = drawerAt(at.cx, at.cy);
  desk.hoverDrawer = null;
  desk.dragging = false;
  if (drawer) return fileThese(desk, desk.pileMembers(st.id), drawer, st.done ? undefined : st);
  desk.stacks = desk.stacks.map((p) => (p.id === st.id ? { ...p, x, y } : p));
  if (await movePile(st, x, y)) await desk.load();
}

/** Save where a pile sits: the Done today pile's spot is a preference. */
export async function movePile(st: CanvasStack, x: number, y: number): Promise<boolean> {
  if (st.done) return !!(await savePref('desk.done_pile', `${Math.round(x)} ${Math.round(y)}`));
  return !!(await attempt(() => api.canvasStackMove(st.id, x, y).then(() => true)));
}

export async function renamePile(desk: Desk, st: CanvasStack, name: string) {
  if (await attempt(() => api.canvasStackRename(st.id, name).then(() => true))) await desk.load();
}

export function pileMenu(desk: Desk, st: CanvasStack): MenuSpec {
  const fan = { label: desk.fanned === st.id ? 'Put them back in the pile' : 'Fan them out', icon: 'open' as const, act: () => (desk.fanned = desk.fanned === st.id ? null : st.id) };
  const open = desk.pileMembers(st.id).filter((c) => c.tray && !c.tray.item.done);
  const closeAll = open.length
    ? [{ label: open.length === 1 ? 'Tick its ticket done' : `Tick all ${open.length} tickets done`, icon: 'check' as const, act: () => void closeTickets(desk, open) }]
    : [];
  if (st.done) {
    return {
      sections: [
        {
          head: `Done today · ${st.count}`,
          items: [
            fan,
            {
              label: 'See all done tickets',
              icon: 'tray',
              act: () => {
                app.itemsTab = 'done';
                setView('items');
              },
            },
            ...fileItem(desk, (key) => void fileThese(desk, desk.pileMembers(st.id), key)),
          ],
        },
      ],
    };
  }
  return {
    sections: [
      {
        head: st.name ?? `A pile of ${st.count}`,
        items: [
          fan,
          ...closeAll,
          { label: 'Rename', icon: 'edit', act: () => (desk.renamingPile = st.id) },
          {
            label: 'Take the pile apart',
            icon: 'x',
            act: () => void attempt(() => api.canvasStackDissolve(st.id).then(() => true)).then((ok) => {
              if (ok) void desk.load();
            }),
          },
          ...fileItem(desk, (key) => void fileThese(desk, desk.pileMembers(st.id), key, st)),
        ],
      },
    ],
  };
}

export async function tidy(desk: Desk) {
  const done = await attempt(() => api.canvasTidy(app.today, desk.deskWidth()));
  if (!done) return;
  await desk.load();
  if (!done.stacks.length) {
    toast('Nothing to tidy: no project has two loose cards.');
    return;
  }
  toast(`Made ${done.stacks.length} pile${done.stacks.length === 1 ? '' : 's'}, one per project`, 'Undo', () =>
    void (async () => {
      for (const id of done.stacks) await attempt(() => api.canvasStackDissolve(id));
      for (const b of done.before) await attempt(() => api.canvasMove(b.kind, b.id, b.x, b.y));
      await desk.load();
    })(),
  );
}
