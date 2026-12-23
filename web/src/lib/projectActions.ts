// Looking after one project, the same from the Projects page and from the project's own page
// (rounds 21 and 27): rename, colour, timesheet code, archive, each with Undo where it helps.

import { api } from './api';
import type { Project } from './api';
import { askText } from './askText.svelte';
import { closeBoard } from './boards.svelte';
import type { MenuSpec } from './menu.svelte';
import { app, attempt, focusLog, projectById, refresh, refreshProjects } from './store.svelte';
import { toast } from './toast.svelte';

type Change = { name?: string; color?: string | null; defaultTimesheetCodeId?: string | null; archived?: boolean };

/** Change one or more things about a project and keep the rest. */
export async function saveProject(id: string, change: Change): Promise<boolean> {
  const p = projectById(id);
  if (!p) return false;
  const input = { name: p.name, color: p.color, defaultTimesheetCodeId: p.defaultTimesheetCodeId, archived: p.archived, ...change };
  if (!(await attempt(() => api.updateProject(id, input)))) return false;
  await attempt(refreshProjects);
  await refresh();
  return true;
}

async function rename(p: Project) {
  const next = await askText({ title: 'Rename the project', label: 'Project name', ok: 'Rename', value: p.name });
  if (next === null || next === p.name) return;
  if (await saveProject(p.id, { name: next })) {
    toast(`${p.name} is now ${next}`, 'Undo', () => void saveProject(p.id, { name: p.name }));
  }
}

export async function archiveProject(p: Project, archived: boolean) {
  if (!(await saveProject(p.id, { archived }))) return;
  toast(archived ? `${p.name} is archived. Its history stays.` : `${p.name} is back`, 'Undo', () => void saveProject(p.id, { archived: !archived }));
}

function logOn(p: Project) {
  // Its page may be open over the Desk.
  closeBoard();
  focusLog(`#${p.name.split(/\s+/)[0] ?? ''} `);
}

/** A project's paper menu, for right-click and the Edit button. */
export function projectMenu(id: string): MenuSpec {
  const p = projectById(id);
  if (!p) return { sections: [] };
  return {
    sections: [
      {
        items: [
          { label: 'Rename…', icon: 'edit', act: () => void rename(p) },
          { label: 'Log time on it', icon: 'log', act: () => logOn(p) },
          { label: p.archived ? 'Bring back' : 'Archive', icon: 'archive', act: () => void archiveProject(p, !p.archived) },
        ],
      },
      { head: 'Colour', swatches: { current: p.color, pick: (c) => void saveProject(p.id, { color: c }) } },
    ],
  };
}

/** Set the Tickets page to this project's open tickets (then show it with `setView`). */
export function projectTickets(id: string): void {
  app.itemsTab = 'open';
  app.itemsProject = id;
}
