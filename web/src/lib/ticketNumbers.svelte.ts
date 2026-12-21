// A ticket's number (round 22): click any ticket number to copy it (it works while
// Shiftbook is protected, like every Copy button), and change a ticket's number when its
// change was cancelled and raised again. The notepad, MOP, time and days stay with it; the
// old number is remembered and shows small under the new one ("was CHG…"), click to copy.

import { api, toApiError } from './api';
import type { OldNumbers } from './api';
import { refreshBell } from './bell.svelte';
import { refreshMops } from './mops.svelte';
import { refreshPins } from './pins.svelte';
import { copyText } from './protection.svelte';
import { attempt, refresh } from './store.svelte';
import { toast } from './toast.svelte';

export const oldNumbers = $state<{ list: OldNumbers[] }>({ list: [] });

/** Ask which tickets had other numbers before. Quiet on failure. */
export async function refreshOldNumbers(): Promise<void> {
  try {
    oldNumbers.list = await api.ticketOldNumbers();
  } catch {
    // The next change tries again.
  }
}

/** The numbers `number` had before, oldest first (ignoring case). */
export function wasOf(number: string): string[] {
  const n = number.trim().toLowerCase();
  return oldNumbers.list.find((o) => o.number.toLowerCase() === n)?.was ?? [];
}

/** Copy a ticket number, saying so. */
export async function copyNumber(number: string, what = number): Promise<void> {
  toast((await copyText(number)) ? `Copied ${what}` : "Couldn't copy here.");
}

/** The "Change ticket number" box: open while `from` is set. */
export const renumber = $state<{ from: string | null; serial: number }>({ from: null, serial: 0 });
let answer: ((to: string | null) => void) | null = null;

/** Answer the box: the new number, or null to cancel. */
export function answerRenumber(to: string | null): void {
  renumber.from = null;
  const done = answer;
  answer = null;
  done?.(to);
}

/** After a number changes, everything that shows tickets loads again. */
async function reload(): Promise<void> {
  await Promise.all([refresh(), refreshMops(), refreshOldNumbers(), refreshBell(), refreshPins()]);
}

/** Ask for a new number for ticket `from`, then change it, with Undo. */
export async function changeTicketNumber(from: string): Promise<void> {
  answer?.(null);
  renumber.from = from;
  renumber.serial += 1;
  const to = await new Promise<string | null>((resolve) => (answer = resolve));
  if (!to?.trim()) return;
  let now: string;
  try {
    now = await api.ticketRenumber(from, to, true);
  } catch (e) {
    const code = toApiError(e).code;
    toast(
      code === 'duplicate'
        ? `${to.trim().toUpperCase()} is already a ticket in Shiftbook, so ${from} can't take its number.`
        : code === 'invalid_input'
          ? 'Type one ticket number, for example CHG0012345.'
          : "Couldn't change the number. Try again.",
    );
    return;
  }
  if (now === from) return;
  await reload();
  toast(`${from} is ${now} now. Its notepad, MOP and time came with it.`, 'Undo', () =>
    void attempt(() => api.ticketRenumber(now, from, false)).then(reload),
  );
}
