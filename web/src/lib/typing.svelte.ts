// The one way a notepad or note saves (round 28), used by every screen that has one. It
// - saves a moment after typing stops, on leaving the box, and before a lock or a close;
// - sends the text it started from, so the app refuses to write over newer text. Then the
//   screen asks which to keep, and with no one there to ask (a lock, a closed window) both
//   are kept;
// - says "Saved" only when it is, and keeps words that can't be saved as a draft.
import { onDestroy, untrack } from 'svelte';
import { toApiError } from './api';
import { draftFor, drafts, flushBoxes, putDraft, removeDraft } from './drafts.svelte';
import { errorMessage } from './messages';
import { settled } from './pending';
import { app } from './store.svelte';

const SAVE_AFTER_MS = 700;
/** Try again this long after a save failed for a reason that may pass (a busy disk). */
const RETRY_MS = 10_000;
/** Longest a lock or a close waits for saves. */
const SETTLE_MS = 5_000;
/** Saving the same text again won't help with these. */
const NO_RETRY = ['too_long', 'invalid_input', 'not_found', 'tray_managed', 'locked'];

/** What is being written in. */
export interface Page {
  /** `entry:`, `ticket:`, `tray:` or `note:` and the id; null for a note not made yet. */
  place: string | null;
  title: () => string;
  /** The text stored now, or null when the record is gone. */
  read: () => Promise<string | null>;
  /** Store `text`; rejects with `text_changed` when the stored text isn't `was` any more. */
  write: (text: string, was: string) => Promise<unknown>;
  /** Something beside the text changed too (a title), and `write` saves it. */
  also?: () => boolean;
}

/** Two texts for the same place, one after the other. */
export function both(newer: string, mine: string): string {
  return newer.trim() ? `${newer.trimEnd()}\n\n${mine}` : mine;
}

const live = new Set<Typing>();

/** True while something typed is not stored anywhere yet; closing the window then waits. */
export const unsaved = $state({ now: false });

function mark(): void {
  unsaved.now = [...live].some((t) => t.waiting);
}

export class Typing {
  text = $state('');
  status = $state<'' | 'waiting' | 'saving' | 'saved' | 'kept'>('');
  /** Why it isn't saved, in plain words. */
  problem = $state('');
  /** Newer text, written somewhere else while there was typing here. */
  clash = $state<string | null>(null);
  #saved = '';
  #page: Page | null = null;
  #timer: ReturnType<typeof setTimeout> | null = null;
  #running: Promise<void> | null = null;
  #closed = false;

  /** Call while setting up a component: saves when it goes, and shows changes made elsewhere. */
  attach(): this {
    live.add(this);
    $effect(() => {
      void app.changed;
      untrack(() => void this.refresh());
    });
    onDestroy(() => void this.close());
    return this;
  }

  /** The screen is going: save, and let go of the record. */
  async close(): Promise<void> {
    this.#closed = true;
    await this.leave().finally(() => {
      this.#listed(this.#page, -1);
      live.delete(this);
      mark();
    });
  }

  /** Typed, and not stored as a draft either. */
  get waiting(): boolean {
    return this.status === 'waiting' || this.status === 'saving';
  }

  get dirty(): boolean {
    return this.text !== this.#saved || !!this.#page?.also?.();
  }

  #listed(page: Page | null, by: number): void {
    const place = page?.place;
    if (place) drafts.open[place] = Math.max(0, (drafts.open[place] ?? 0) + by);
  }

  /** Show `page`, whose stored text is `stored`. Call `leave` on the one before first. */
  open(page: Page | null, stored: string): void {
    // A screen that went while its text was still loading must not claim the record: its unsaved
    // words would look as if they were on screen.
    if (this.#closed) return;
    this.#listed(this.#page, -1);
    this.#listed(page, 1);
    this.#page = page;
    this.#stop();
    this.text = this.#saved = stored;
    this.clash = null;
    this.status = '';
    this.problem = '';
    const draft = page?.place ? draftFor(page.place) : undefined;
    if (!draft) return mark();
    // Words a save was refused for: show them again, and try once more.
    this.text = draft.body;
    const was = draft.was ?? '';
    if (stored.trim() !== was.trim() && stored.trim() !== draft.body.trim()) this.clash = stored;
    else this.typed();
  }

  /** The note being written now exists: from here on saves go to it. */
  became(page: Page): void {
    if (this.#page?.place) removeDraft(this.#page.place);
    this.#listed(this.#page, -1);
    this.#listed(page, 1);
    this.#page = page;
  }

  /** Call on every change. */
  typed(): void {
    this.status = 'waiting';
    this.#stop();
    this.#timer = setTimeout(() => void this.save(), SAVE_AFTER_MS);
    mark();
  }

  #stop(): void {
    if (this.#timer !== null) clearTimeout(this.#timer);
    this.#timer = null;
  }

  /** Save now, if there is anything to save. True when everything here is stored. */
  async save(): Promise<boolean> {
    this.#stop();
    // One at a time: each save starts from what the one before stored.
    while (this.#running) await this.#running;
    if (this.clash !== null) {
      // Still being asked about; what is typed meanwhile is kept.
      await this.#keep();
      return false;
    }
    if (!this.dirty) {
      if (this.waiting || this.status === 'kept') this.#clean('');
      return true;
    }
    this.#running = this.#write().finally(() => {
      this.#running = null;
      mark();
    });
    await this.#running;
    return !this.dirty && this.clash === null;
  }

  #clean(status: '' | 'saved'): void {
    this.status = status;
    this.problem = '';
    if (this.#page?.place) removeDraft(this.#page.place);
    mark();
  }

  async #write(): Promise<void> {
    const page = this.#page;
    if (!page) return;
    const body = this.text;
    this.status = 'saving';
    try {
      await page.write(body, this.#saved);
      this.#saved = body;
      if (this.dirty) {
        // More was typed meanwhile.
        this.status = 'waiting';
        this.#timer ??= setTimeout(() => void this.save(), SAVE_AFTER_MS);
      }
      else this.#clean('saved');
    } catch (e) {
      const { code } = toApiError(e);
      if (code === 'text_changed') {
        const newer = await page.read().catch(() => null);
        if (newer !== null) this.clash = newer;
      }
      this.problem = errorMessage(e);
      await this.#keep();
      if (this.clash === null && !NO_RETRY.includes(code) && this.#timer === null) {
        this.#timer = setTimeout(() => void this.save(), RETRY_MS);
      }
    }
  }

  /** Keep the words here as a draft: they aren't in the note itself. */
  async #keep(): Promise<void> {
    const page = this.#page;
    if (!page?.place) return;
    const kept = await putDraft({ place: page.place, title: page.title(), body: this.text, was: this.#saved });
    // Typing that went on meanwhile has its own save coming.
    if (kept && this.#timer === null) this.status = 'kept';
    mark();
  }

  /** Before going away (another note, a closed window, a lock): save, and when newer text is in
   *  the way keep both, as there is no one left to ask. */
  async leave(): Promise<void> {
    if (await this.save()) return;
    if (this.clash === null) return this.#stop();
    this.keepBoth();
    await this.save();
    this.#stop();
  }

  /** Someone wrote here too: keep their words with these under them. */
  keepBoth(): void {
    if (this.clash === null) return;
    const newer = this.clash;
    this.text = both(newer, this.text);
    this.#saved = newer;
    this.clash = null;
    void this.save();
  }

  /** Write these words over the newer ones. */
  keepMine(): void {
    if (this.clash === null) return;
    this.#saved = this.clash;
    this.clash = null;
    void this.save();
  }

  /** Drop these words and show the newer ones. */
  useNewer(): void {
    if (this.clash === null) return;
    this.text = this.#saved = this.clash;
    this.clash = null;
    this.#clean('');
  }

  /** Forget the typing here (the record is being deleted). */
  forget(): void {
    this.#stop();
    this.text = this.#saved;
    this.clash = null;
    this.#clean('');
  }

  /** Load the text again when nothing here waits to be saved. */
  async refresh(): Promise<void> {
    const page = this.#page;
    const free = () =>
      this.#page === page && !this.dirty && this.clash === null && this.#timer === null && !this.#running;
    if (!page?.place || !free()) return;
    const now = await page.read().catch(() => null);
    if (now === null || !free()) return;
    // Saving trims blank lines around the text. Only replace the box when the words differ, or a
    // new line just typed would vanish and the cursor jump back.
    if (now.trim() !== this.text.trim()) this.text = this.#saved = now;
  }
}

/**
 * Save everything typed anywhere, before the page goes away. Leaving the box with the cursor
 * first runs the saves that wait for that (names, settings, a jot on the Desk). Never holds
 * a lock up for more than a few seconds.
 */
export async function settleTyping(): Promise<void> {
  const all = async () => {
    const at = document.activeElement;
    if (at instanceof HTMLElement) at.blur();
    await Promise.all([...live].map((t) => t.leave().catch(() => undefined)));
    await settled();
    await flushBoxes();
  };
  await Promise.race([all(), new Promise((stop) => setTimeout(stop, SETTLE_MS))]);
}
