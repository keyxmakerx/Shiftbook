// Typing that isn't saved anywhere yet, kept in the encrypted data file (round 28) so a lock, a
// crash or a save that was refused never loses it. Two kinds:
// - boxes ("box:jot"): a half-written jot, Log work, a form. `keepBox` keeps one as it is
//   typed and puts it back the next time the box shows.
// - notepads ("note:<id>"): only when a save was refused (see typing.svelte.ts).
import { onDestroy, untrack } from 'svelte';
import { api } from './api';
import type { Draft } from './api';

const KEEP_AFTER_MS = 700;

export const drafts = $state<{
  loaded: boolean;
  list: Draft[];
  /** Notepads on screen now, by place: those show their own unsaved words. */
  open: Record<string, number>;
}>({ loaded: false, list: [], open: {} });

/** Read them after unlocking, before any box shows. */
export async function loadDrafts(): Promise<void> {
  drafts.list = await api.drafts().catch(() => []);
  drafts.loaded = true;
}

export function draftFor(place: string): Draft | undefined {
  return drafts.list.find((d) => d.place === place);
}

// One after another, so an older write never lands on a newer one.
let queue: Promise<unknown> = Promise.resolve();

/** Keep `draft`, in place of what its place had. True once it is safely stored. */
export function putDraft(draft: Draft): Promise<boolean> {
  drafts.list = [...drafts.list.filter((d) => d.place !== draft.place), draft];
  const done = queue.then(() => api.keepDraft(draft)).then(
    () => true,
    () => false,
  );
  queue = done;
  return done;
}

export function removeDraft(place: string): void {
  if (!draftFor(place)) return;
  drafts.list = drafts.list.filter((d) => d.place !== place);
  queue = queue.then(() => api.dropDraft(place)).catch(() => undefined);
}

const flushes = new Set<() => void>();

/** Keep everything still being typed in boxes, and wait until it is stored. */
export async function flushBoxes(): Promise<void> {
  for (const flush of flushes) flush();
  await queue;
}

/**
 * Keep what's typed in a box until it is used. Call while setting up a component. `get` is
 * the text now ('' for nothing worth keeping), `put` shows kept text again, and `place` can
 * change (another entry) or be null while there is nothing to type in yet. When the place
 * changes, `put` gets that place's text or ''.
 */
export function keepBox(place: string | (() => string | null), get: () => string, put: (text: string) => void): void {
  let at: string | null = null;
  let last = '';
  let timer: ReturnType<typeof setTimeout> | null = null;

  function flush() {
    if (timer === null) return;
    clearTimeout(timer);
    timer = null;
    if (at) void putDraft({ place: at, title: '', body: last, was: null });
  }

  $effect(() => {
    const now = typeof place === 'function' ? place() : place;
    const text = get();
    untrack(() => {
      if (now !== at) {
        flush();
        const first = at === null;
        at = now;
        if (!now) return;
        last = '';
        // Words handed to the box as it opened win over what was kept.
        if (!first || !text.trim()) {
          last = draftFor(now)?.body ?? '';
          put(last);
          return;
        }
      }
      if (!at || text === last) return;
      last = text;
      if (timer !== null) clearTimeout(timer);
      timer = null;
      if (text.trim()) timer = setTimeout(flush, KEEP_AFTER_MS);
      else removeDraft(at);
    });
  });

  flushes.add(flush);
  onDestroy(() => {
    flush();
    flushes.delete(flush);
  });
}
