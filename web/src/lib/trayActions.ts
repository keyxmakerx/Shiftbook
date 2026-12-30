// What you can do to one ticket 's line for a day, shared by the day's list and by
// ticket cards on the Desk: tick it done or keep it open, give it
// a project, carry it into today, take it out, plus the paper menu that offers all of them.
import { api } from './api';
import type { CarriedItem, TrayDay, TrayItem } from './api';
import { comeBackDay, followUpItem } from './bringUp';
import { attachMop, mopsMenu, mopsOn, openMop } from './mops.svelte';
import { fmtMinutes } from './format';
import { loggedWords, redoLogged, undoLogged } from './logged';
import type { MenuItem, MenuSpec } from './menu.svelte';
import { newProjectChoice } from './newProject';
import { pinMenuItem } from './pins.svelte';
import { copyText } from './protection.svelte';
import { app, attempt, flashEntry, projectById, refresh } from './store.svelte';
import { responseButton } from './responses';
import { openLinkItems } from './ticketLinks';
import { toast } from './toast.svelte';
import { repeating, repeatingChoices } from './repeating.svelte';
import { openWindow } from './windows.svelte';
import { changeTicketNumber, wasOf } from './ticketNumbers.svelte';

/** Show a changed tray: the open day's tray updates, everything else reloads. */
export async function applyTray(day: TrayDay | undefined): Promise<void> {
  if (!day) return;
  if (app.tray?.date === day.date) app.tray = day;
  await refresh();
  if (day.entryId && day.date === app.selected) flashEntry(day.entryId);
}

export async function setTrayDone(item: TrayItem, done: boolean): Promise<void> {
  await applyTray(await attempt(() => api.traySetDone(item.id, done)));
  toast(
    done ? `${item.ticket} is done` : `${item.ticket} is still open. It comes back each day until you tick it.`,
    'Undo',
    () => void attempt(() => api.traySetDone(item.id, !done)).then(applyTray),
    () => void attempt(() => api.traySetDone(item.id, done)).then(applyTray),
    done ? responseButton(item.ticket) : null,
  );
}

export async function setTrayProject(item: TrayItem, projectId: string | null): Promise<void> {
  const before = item.projectId;
  if (before === projectId) return;
  await applyTray(await attempt(() => api.traySetProject(item.id, projectId)));
  const name = projectById(projectId)?.name;
  toast(name ? `${item.ticket}'s time now counts under ${name}` : `${item.ticket} is back in the day's Tickets entry`, 'Undo', () => {
    void attempt(() => api.traySetProject(item.id, before)).then(applyTray);
  });
}

/** Count a tray ticket's time under a repeating thing (round 15), or back in Tickets. */
export async function setTrayRepeating(item: TrayItem, recurringId: string | null): Promise<void> {
  const before = { projectId: item.projectId, recurringId: item.recurringId };
  if (before.recurringId === recurringId && before.projectId === null) return;
  await applyTray(await attempt(() => api.traySetRecurring(item.id, recurringId)));
  const name = repeating.items.find((r) => r.id === recurringId)?.name;
  toast(name ? `${item.ticket}'s time now counts under ${name}` : `${item.ticket} is back in the day's Tickets entry`, 'Undo', () => {
    const back = before.projectId
      ? api.traySetProject(item.id, before.projectId)
      : api.traySetRecurring(item.id, before.recurringId);
    void attempt(() => back).then(applyTray);
  });
}

/** Work on a still-open ticket again today: it joins today's tray with 15 minutes. */
export async function carryTray(item: TrayItem): Promise<void> {
  await applyTray(await attempt(() => api.trayCarry(item.id, app.selected)));
}

/** Tick a still-open ticket from before done (or back): a tray ticket, or one on an entry. */
export async function setCarriedDone(item: CarriedItem, done: boolean): Promise<void> {
  if (!item.entryId) return setTrayDone(item, done);
  const set = async (d: boolean) => {
    if (await attempt(() => api.ticketSetDone(item.id, d))) await refresh();
  };
  await set(done);
  toast(
    done ? `${item.ticket} is done` : `${item.ticket} is still open. It comes back each day until you tick it.`,
    'Undo',
    () => void set(!done),
    () => void set(done),
    done ? responseButton(item.ticket) : null,
  );
}

/** Work on a still-open ticket from before again: it joins the open day's tray with 15 minutes. */
export async function carryCarried(item: CarriedItem): Promise<void> {
  if (!item.entryId) return carryTray(item);
  await applyTray(await attempt(() => api.trayAdd(app.selected, item.ticket)));
}

/**
 * Put time on a ticket today (round 21: a finished MOP run offers how long it took), the way
 * Log work would: on the ticket's line, or the entry it is part of.
 */
export async function logTicketTime(ticket: string, minutes: number): Promise<void> {
  // A ticket already ticked done stays done: the time is for work that is finished.
  const item = (await attempt(() => api.items([ticket])))?.[0];
  const did = await attempt(() => api.quickLog(app.today, ticket, minutes, null));
  if (!did) return;
  if (item?.done) await attempt(() => api.itemSetDone(item.id, true, app.today));
  await refresh();
  toast(
    loggedWords(did, minutes),
    'Undo',
    () => void attempt(() => undoLogged(did, minutes)).then(refresh),
    () => void attempt(() => redoLogged(did, minutes)).then(refresh),
  );
}

export async function removeTray(item: TrayItem): Promise<void> {
  await applyTray(await attempt(() => api.trayRemove(item.id)));
  toast(`Took ${item.ticket} off the day`, 'Undo', () => {
    void attempt(() => api.trayRestore(item.id)).then(applyTray);
  }, () => void attempt(() => api.trayRemove(item.id)).then(applyTray));
}

async function stepTray(item: TrayItem, by: number) {
  const next = Math.max(0, Math.min(480, item.minutes + by));
  if (next !== item.minutes) await applyTray(await attempt(() => api.traySetMinutes(item.id, next)));
}

async function copy(text: string, what: string) {
  toast((await copyText(text)) ? `Copied ${what}` : "Couldn't copy here.");
}

/** "Copy old number CHG…" for each number a ticket had before (round 22), newest first. */
export function oldNumberItems(ticket: string): MenuItem[] {
  return [...wasOf(ticket)]
    .reverse()
    .map((n) => ({ label: `Copy old number ${n}`, icon: 'copy' as const, act: () => void copy(n, `the old number, ${n}`) }));
}

/**
 * A tray ticket's paper menu. `notepad` opens its notepad where it is shown. About a dozen
 * rows (the daily-use review, 10 Nov): time, days and projects open in place under their own
 * row; copying, pinning and attaching a MOP are under More.
 */
export function trayMenu(item: TrayItem, notepad?: () => void): MenuSpec {
  const items: MenuItem[] = [
    item.done
      ? { label: 'Not done yet (keep it open)', icon: 'clock', act: () => void setTrayDone(item, false) }
      : { label: 'Done', icon: 'check', act: () => void setTrayDone(item, true) },
  ];
  if (notepad) items.push({ label: item.note ? 'Open the notepad' : 'Write in the notepad', icon: 'edit', act: notepad });
  // Its MOP (round 18) when it has one; attaching one from a template is under More.
  const runs = mopsOn(item.ticket).length;
  if (runs > 1) items.push({ label: 'Open a MOP', icon: 'book', value: String(runs), sub: mopsMenu(item.ticket).sections.slice(0, 1) });
  else if (runs) items.push({ label: 'Open its MOP', icon: 'book', act: () => openMop(item.ticket) });
  // Its link in the browser (round 21), when a link field matches; copying it is under More.
  items.push(...openLinkItems(item.ticket, item.links));
  items.push(
    {
      label: 'Time',
      icon: 'clock',
      value: fmtMinutes(item.minutes),
      sub: [
        {
          items: [
            { label: 'Add 5 minutes', icon: 'plus', act: () => void stepTray(item, 5) },
            { label: 'Take away 5 minutes', icon: 'minus', act: () => void stepTray(item, -5) },
          ],
        },
      ],
    },
  );
  // A done ticket has nothing to come back for; one whose card still has a day can lose it.
  if (!item.done) items.push(followUpItem('ticket', item.ticket, item.ticket));
  else if (comeBackDay('tray', item.id)) items.push(followUpItem('tray', item.id, item.ticket));
  const choices = [
    ...app.projects
      .filter((p) => !p.archived || p.id === item.projectId)
      .map((p) => ({ label: p.name, color: p.color, checked: p.id === item.projectId, act: () => void setTrayProject(item, p.id) })),
    {
      label: 'No project',
      color: null,
      checked: item.projectId === null && item.recurringId === null,
      act: () => void setTrayProject(item, null),
    },
    ...repeatingChoices(item.recurringId, (id) => void setTrayRepeating(item, id)),
    newProjectChoice((id) => void setTrayProject(item, id)),
  ];
  const under = choices.find((c) => c.checked)?.label;
  items.push({ label: 'Counts under', icon: 'folder', ...(under ? { value: under } : {}), sub: [{ choices }] });
  const more: MenuItem[] = [
    pinMenuItem('tray', item.id),
    { label: 'Pop out the notepad', icon: 'expand', act: () => openWindow('tray', item.id) },
    { label: 'Copy ticket number', icon: 'copy', act: () => void copy(item.ticket, item.ticket) },
    ...oldNumberItems(item.ticket),
    ...item.links.map((l) => ({
      label: `Copy ${l.fieldName} link`,
      icon: 'link' as const,
      act: () => void copy(l.url, 'the link'),
    })),
    { label: 'Change ticket number…', icon: 'edit', act: () => void changeTicketNumber(item.ticket) },
  ];
  more.push({ label: runs ? 'Attach another MOP…' : 'Attach a MOP…', icon: 'book', act: () => attachMop(item.ticket) });
  items.push({ label: 'More', icon: 'more', sub: [{ items: more }] });
  return {
    sections: [
      { head: `${item.ticket} · ${fmtMinutes(item.minutes)}`, items },
      { items: [{ label: 'Take off this day', icon: 'trash', danger: true, act: () => void removeTray(item) }] },
    ],
  };
}

/**
 * The paper menu of a still-open ticket from before. One on an entry has no tray row to
 * change, so it gets the few things that apply: done, work on it again, copy.
 */
export function carriedMenu(item: CarriedItem, notepad?: () => void): MenuSpec {
  if (!item.entryId) return trayMenu(item, notepad);
  return {
    sections: [
      {
        head: item.entryTitle ? `${item.ticket} · on ${item.entryTitle}` : item.ticket,
        items: [
          { label: 'Done', icon: 'check', act: () => void setCarriedDone(item, true) },
          {
            label: app.selected === app.today ? 'Worked on it today' : 'Worked on it this day',
            icon: 'plus',
            act: () => void carryCarried(item),
          },
          followUpItem('ticket', item.ticket, item.ticket),
          { label: 'Copy ticket number', icon: 'copy', act: () => void copy(item.ticket, item.ticket) },
          ...openLinkItems(item.ticket, item.links),
          ...oldNumberItems(item.ticket),
          ...item.links.map((l) => ({
            label: `Copy ${l.fieldName} link`,
            icon: 'link' as const,
            act: () => void copy(l.url, 'the link'),
          })),
          { label: 'Change ticket number…', icon: 'edit', act: () => void changeTicketNumber(item.ticket) },
        ],
      },
    ],
  };
}
