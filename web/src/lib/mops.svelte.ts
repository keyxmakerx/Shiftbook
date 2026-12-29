// MOPs on their change ticket (round 18): every MOP's run, so ticket cards and boxes can show
// "MOP · Ready", and the Attach a MOP picker. Loaded after unlock and on every change.
import { api } from './api';
import type { MopRun, MopStatus } from './api';
import type { MenuSpec } from './menu.svelte';
import { ownName, readFiles, runTickets } from './mop';
import { app, attempt } from './store.svelte';
import { toast } from './toast.svelte';
import { openWindow } from './windows.svelte';

export const mops = $state<{ list: MopRun[]; attach: { ticket: string; title: string; templateId?: string } | null }>({
  list: [],
  attach: null,
});

export const STATUS_WORD: Record<MopStatus, string> = {
  draft: 'Draft',
  ready: 'Ready',
  running: 'Running',
  done: 'Done',
  backed_out: 'Backed out',
};

/** Ask for every MOP's run. Quiet on failure. */
export async function refreshMops(): Promise<void> {
  try {
    mops.list = await api.mopRuns(null);
  } catch {
    // The next change tries again.
  }
}

/** A MOP opens in a window big enough to run it. */
export function openMopWindow(id: string): void {
  openWindow('note', id, { w: 640, h: 560 });
}

/** Every MOP on a ticket, newest first (ignoring case). */
export function mopsOn(ticket: string): MopRun[] {
  const t = ticket.trim().toLowerCase();
  return mops.list.filter((r) => runTickets(r).some((n) => n.toLowerCase() === t));
}

/** The newest MOP on a ticket, if any. */
export function mopFor(ticket: string): MopRun | null {
  return mopsOn(ticket)[0] ?? null;
}

/** A ticket's MOPs to pick from, and adding another. */
export function mopsMenu(ticket: string, title = ''): MenuSpec {
  return {
    sections: [
      {
        head: `MOPs on ${ticket}`,
        items: mopsOn(ticket).map((r) => ({
          label: ownName(r.title, ticket) || 'MOP',
          icon: 'book',
          hint: STATUS_WORD[r.status],
          act: () => openMopWindow(r.mopId),
        })),
      },
      { items: [{ label: 'Attach another MOP…', icon: 'plus', act: () => attachMop(ticket, title) }] },
    ],
  };
}

/** The ticket's MOP: open its newest one, or pick a template for a new one. `title` is what
 *  the work is called, for a template's {{title}} blank. */
export function openMop(ticket: string, title = ''): void {
  const run = mopFor(ticket);
  if (run) openMopWindow(run.mopId);
  else attachMop(ticket, title);
}

/** Pick a template (or page, or blank) for a new MOP on `ticket`. */
export function attachMop(ticket: string, title = '', templateId?: string): void {
  mops.attach = { ticket, title, templateId };
}

/** Make a MOP and open it in a window. */
export async function makeMop(
  ticket: string,
  from: { templateId?: string; pageId?: string; values?: [string, string][]; title?: string },
): Promise<void> {
  const note = await attempt(() =>
    api.attachMop(ticket, from.templateId ?? null, from.pageId ?? null, from.values ?? [], from.title ?? '', app.today),
  );
  if (note) await attached(note.id);
}

/** Most files taken at once. */
const MAX_FILES = 20;

/** Copy dropped or picked files in, each as a MOP on the ticket. One opens straight away;
 *  several are on the ticket's chip. Gives back why, in plain words, for each file that can't
 *  be used (the picker then stays open to say so). */
export async function makeMopsFromFiles(ticket: string, files: FileList): Promise<string[]> {
  if (files.length > MAX_FILES) return [`That's ${files.length} files. Up to ${MAX_FILES} at a time, please.`];
  // A folder, or a file that has gone: the browser can't read it.
  const read = await readFiles(files).catch(() => null);
  if (!read) return ["That couldn't be read. Drop text files, not a folder."];
  const made: string[] = [];
  const problems: string[] = [];
  for (const file of read) {
    const done = await attempt(() => api.attachMopFile(ticket, file, app.today));
    if (!done) {
      problems.push(`${file.name}: this one wasn't added.`);
      continue;
    }
    made.push(...done.made.map((n) => n.id));
    problems.push(...done.skipped.map((s) => `${s.name}: ${s.why}`));
  }
  const [only] = made;
  if (!only) return problems;
  if (made.length === 1 && !problems.length) await attached(only);
  else {
    if (!problems.length) mops.attach = null;
    await refreshMops();
    app.changed += 1;
  }
  const what = made.length === 1 ? '1 MOP' : `${made.length} MOPs`;
  toast(`${what} added to ${ticket} and encrypted. Your ${read.length === 1 ? 'file is' : 'files are'} unchanged.`);
  return problems;
}

/** A new MOP is on its ticket: close the picker and open the MOP. */
async function attached(id: string): Promise<void> {
  mops.attach = null;
  await refreshMops();
  app.changed += 1;
  openMopWindow(id);
}
