// Boxes on the Desk: project areas and labelled boxes, and drawing a new one.
import { api } from '../api';
import { areaAt, boxAround, cardIn, NEW_AREA, type DeskBox, type Rect } from '../canvasView';
import type { MenuSpec } from '../menu.svelte';
import { openBoard } from '../boards.svelte';
import { attempt, projectById, refresh, refreshProjects } from '../store.svelte';
import { toast } from '../toast.svelte';
import { keyOf } from './refs';
import { giveProject } from './projects';
import { movePile } from './piles';
import type { Desk } from './desk.svelte';

/** Save a box where it is now (a project's area or a labelled box). */
function saveBox(b: DeskBox) {
  return b.projectId
    ? api.canvasArea(b.projectId, b.x, b.y, b.w, b.h)
    : api.canvasLabelSave(b.labelId, b.label, b.x, b.y, b.w, b.h, b.collapsed).then(() => undefined);
}

/** Show a box's change at once, before the Desk reloads. */
function putBox(desk: Desk, b: DeskBox) {
  if (b.projectId) desk.areas = desk.areas.map((a) => (a.projectId === b.projectId ? { ...a, x: b.x, y: b.y, w: b.w, h: b.h, collapsed: b.collapsed } : a));
  else desk.labels = desk.labels.map((l) => (l.id === b.labelId ? { ...l, label: b.label, x: b.x, y: b.y, w: b.w, h: b.h, collapsed: b.collapsed } : l));
}

export function areaMove(desk: Desk, index: number, dx: number, dy: number, done: boolean) {
  if (!desk.areaDrag) {
    const members = new Set(desk.cards.filter((c) => !c.stack && areaAt(desk.boxes, c.x, c.y) === index).map(keyOf));
    const inside = new Set(desk.stacks.filter((st) => areaAt(desk.boxes, st.x, st.y) === index).map((st) => st.id));
    desk.areaDrag = { index, dx, dy, members, piles: inside };
  } else desk.areaDrag = { ...desk.areaDrag, dx, dy };
  if (!done) return;
  const drag = desk.areaDrag;
  desk.areaDrag = null;
  const b = desk.boxes[index]!;
  if (drag.dx === 0 && drag.dy === 0) return;
  const moved = { ...b, x: b.x + drag.dx, y: b.y + drag.dy };
  putBox(desk, moved);
  desk.cards = desk.cards.map((c) => (drag.members.has(keyOf(c)) ? { ...c, x: c.x + drag.dx, y: c.y + drag.dy, placed: true } : c));
  desk.stacks = desk.stacks.map((st) => (drag.piles.has(st.id) ? { ...st, x: st.x + drag.dx, y: st.y + drag.dy } : st));
  void (async () => {
    await attempt(() => saveBox(moved));
    for (const c of desk.cards.filter((c) => drag.members.has(keyOf(c)))) {
      await attempt(() => api.canvasMove(c.kind, c.id, c.x, c.y));
    }
    for (const st of desk.stacks.filter((st) => drag.piles.has(st.id))) await movePile(st, st.x, st.y);
    await desk.load();
  })();
}

export async function areaResize(desk: Desk, index: number, w: number, h: number) {
  const b = { ...desk.boxes[index]!, w, h };
  putBox(desk, b);
  await attempt(() => saveBox(b));
}

export async function toggleBox(desk: Desk, b: DeskBox) {
  const next = { ...b, collapsed: !b.collapsed };
  putBox(desk, next);
  if (b.projectId) await attempt(() => api.canvasAreaCollapse(b.projectId!, next.collapsed));
  else await attempt(() => saveBox(next));
  await desk.load();
}

export async function renameBox(desk: Desk, b: DeskBox, label: string) {
  const next = { ...b, label };
  putBox(desk, next);
  if (await attempt(() => saveBox(next).then(() => true))) await desk.load();
}

export async function removeLabel(desk: Desk, b: DeskBox) {
  const id = b.labelId!;
  if (!(await attempt(() => api.canvasLabelRemove(id, true).then(() => true)))) return;
  await desk.load();
  toast(`Took “${b.label}” off the Desk. Its cards stay.`, 'Undo', () => {
    void attempt(() => api.canvasLabelRemove(id, false)).then(desk.load);
  });
}

export async function addArea(desk: Desk, projectId: string, x: number, y: number) {
  if (!(await attempt(() => api.canvasArea(projectId, x, y, NEW_AREA.w, NEW_AREA.h).then(() => true)))) return;
  await desk.load();
  toast(`Drop cards into ${projectById(projectId)?.name ?? 'the area'} to give them that project.`);
}

export function boxMenu(desk: Desk, b: DeskBox): MenuSpec {
  const fold = { label: b.collapsed ? 'Open it out' : 'Fold it up', icon: b.collapsed ? ('down' as const) : ('up' as const), act: () => void toggleBox(desk, b) };
  if (!b.projectId) {
    return {
      sections: [
        {
          head: b.label,
          items: [
            fold,
            { label: 'Rename', icon: 'edit', act: () => (desk.renaming = b.key) },
            { label: 'Take the box off the Desk', icon: 'trash', danger: true, act: () => void removeLabel(desk, b) },
          ],
        },
      ],
    };
  }
  const a = desk.areas.find((x) => x.projectId === b.projectId)!;
  const p = projectById(a.projectId);
  return {
    sections: [
      {
        head: `${p?.name ?? 'Project'} area`,
        items: [
          { label: 'Open full screen', icon: 'expand', act: () => openBoard(`project:${a.projectId}`) },
          fold,
          // The project's colour opens in place (the daily-use review, 10 Nov).
          ...(p
            ? [
                {
                  label: 'Colour',
                  icon: 'palette' as const,
                  sub: [
                    {
                      swatches: {
                        current: p.color,
                        pick: (c: string) =>
                          void attempt(() =>
                            api.updateProject(p.id, { name: p.name, color: c, defaultTimesheetCodeId: p.defaultTimesheetCodeId, archived: p.archived }),
                          ).then(refreshProjects),
                      },
                    },
                  ],
                },
              ]
            : []),
          {
            label: 'Take the area off the Desk',
            icon: 'trash',
            danger: true,
            act: () =>
              void attempt(() => api.canvasAreaRemove(a.projectId).then(() => true)).then(async (ok) => {
                if (!ok) return;
                await desk.load();
                toast('Area taken off the Desk. The project and its cards stay.', 'Undo', () => {
                  void attempt(() => api.canvasArea(a.projectId, a.x, a.y, a.w, a.h)).then(desk.load);
                });
              }),
          },
        ],
      },
    ],
  };
}

export function askBox(desk: Desk, rect: Rect, sx: number, sy: number) {
  const w = desk.board?.clientWidth ?? 800;
  const h = desk.board?.clientHeight ?? 600;
  desk.drawn = { rect, sx: Math.min(Math.max(8, sx), w - 310), sy: Math.min(Math.max(8, sy), h - 260) };
}

/** "Box these": a box just around the selected cards. */
export function boxSelection(desk: Desk) {
  const picked = desk.cards.filter((c) => desk.selected.has(keyOf(c)));
  if (!picked.length) return;
  const rect = boxAround(picked);
  const corner = { x: (rect.x + rect.w) * desk.view.zoom + desk.view.x, y: rect.y * desk.view.zoom + desk.view.y };
  askBox(desk, rect, corner.x + 8, corner.y);
}

export async function boxForProject(desk: Desk, projectId: string) {
  const d = desk.drawn;
  if (!d) return;
  const inside = desk.cards.filter((c) => cardIn(d.rect, c.x, c.y));
  desk.drawn = null;
  if (!(await attempt(() => api.canvasArea(projectId, d.rect.x, d.rect.y, d.rect.w, d.rect.h).then(() => true)))) return;
  const undo = await giveProject(inside, projectId);
  desk.selected = new Set();
  await refresh();
  await desk.load();
  const name = projectById(projectId)?.name ?? 'the project';
  toast(undo.length ? `${undo.length} card${undo.length === 1 ? '' : 's'} now in ${name}` : `Box for ${name}`, undo.length ? 'Undo' : undefined, undo.length
    ? () => void (async () => {
        for (const u of undo) await attempt(u);
        await refresh();
        await desk.load();
      })()
    : undefined);
}

export async function boxForNewProject(desk: Desk, name: string) {
  const made = await attempt(() => api.createProject(name, null));
  if (!made) return;
  await refreshProjects();
  await boxForProject(desk, made.id);
}

export async function boxWithLabel(desk: Desk, label: string) {
  const d = desk.drawn;
  desk.drawn = null;
  if (!d) return;
  if (!(await attempt(() => api.canvasLabelSave(null, label, d.rect.x, d.rect.y, d.rect.w, d.rect.h, false)))) return;
  desk.selected = new Set();
  await desk.load();
  toast(`Box “${label}”. Drag its name to move it with its cards; ▴ folds it up.`);
}
