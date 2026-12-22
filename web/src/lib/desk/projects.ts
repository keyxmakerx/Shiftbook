// Giving cards a project, by a box, a drawer or a drop.
import { api, type CanvasCard as Card } from '../api';
import { input as entryInput, moveEntryTo } from '../entryActions';
import { sameWork } from '../sameWork';
import { attempt, projectById } from '../store.svelte';
import { toast } from '../toast.svelte';
import type { Desk } from './desk.svelte';

export async function setProject(desk: Desk, card: Card, projectId: string | null) {
  if (card.entry) {
    await moveEntryTo(card.entry, projectId, card.work);
    return;
  }
  const note = card.note;
  if (!note) return;
  const write = (pid: string | null) =>
    api.updateNote(note.id, { kind: note.kind, title: note.title, body: note.body, projectId: pid, tags: note.tags.join(', ') });
  if (!(await attempt(() => write(projectId)))) return;
  await desk.load();
  toast(`Moved to ${projectById(projectId)?.name ?? 'No project'}`, 'Undo', () => {
    void attempt(() => write(note.projectId)).then(desk.load);
  });
}

/** Give cards a project together, with one Undo for all of them. */
export async function giveProject(list: Card[], projectId: string) {
  const undo: (() => Promise<unknown>)[] = [];
  for (const c of list) {
    if (c.entry && !c.entry.isTray && sameWork(c.entry, c.work).some((e) => e.projectId !== projectId)) {
      // The same work folded into the card moves with it, so the card stays one card.
      for (const e of sameWork(c.entry, c.work)) {
        if (e.projectId === projectId) continue;
        if (await attempt(() => api.updateEntry(e.id, entryInput(e, { projectId })))) {
          undo.push(() => api.updateEntry(e.id, entryInput(e, {})));
        }
      }
    } else if (c.note && c.note.projectId !== projectId) {
      const n = c.note;
      const write = (pid: string | null) =>
        api.updateNote(n.id, { kind: n.kind, title: n.title, body: n.body, projectId: pid, tags: n.tags.join(', ') });
      if (await attempt(() => write(projectId))) undo.push(() => write(n.projectId));
    } else if (c.tray && c.tray.item.projectId !== projectId) {
      const t = c.tray.item;
      if (await attempt(() => api.traySetProject(t.id, projectId))) undo.push(() => api.traySetProject(t.id, t.projectId));
    }
  }
  return undo;
}
