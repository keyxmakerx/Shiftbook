import { beforeEach, describe, expect, it, vi } from 'vitest';

const kept = vi.hoisted(() => ({ list: [] as { place: string; body: string; was: string | null }[] }));
vi.mock('./api', async () => {
  const { ApiError, toApiError } = await import('./api/DataApi');
  return {
    ApiError,
    toApiError,
    api: {
      keepDraft: async (d: { place: string; body: string; was: string | null }) => {
        kept.list = [...kept.list.filter((k) => k.place !== d.place), d];
      },
      dropDraft: async (place: string) => {
        kept.list = kept.list.filter((k) => k.place !== place);
      },
    },
  };
});

import { ApiError } from './api';
import { drafts } from './drafts.svelte';
import { both, Typing, type Page } from './typing.svelte';

/** A stored note that refuses to be written over, like the app does. */
function noteOf(text: string) {
  const store = { text, writes: 0, fail: null as 'too_long' | 'storage_error' | null, slow: 0 };
  const page: Page = {
    place: 'note:1',
    title: () => 'Printer',
    read: async () => store.text,
    write: async (now, was) => {
      if (store.slow) await new Promise((r) => setTimeout(r, store.slow));
      if (store.fail) throw new ApiError(store.fail);
      if (store.text.trim() !== was.trim() && store.text.trim() !== now.trim()) throw new ApiError('text_changed');
      store.text = now.trim();
      store.writes++;
    },
  };
  return { store, page };
}

function type(t: Typing, text: string) {
  t.text = text;
  t.typed();
}

beforeEach(() => {
  vi.useFakeTimers();
  kept.list = [];
  drafts.list = [];
  drafts.open = {};
});

describe('typing', () => {
  it('saves a moment after typing stops', async () => {
    const { store, page } = noteOf('one');
    const t = new Typing();
    t.open(page, 'one');
    type(t, 'one two');
    expect(t.status).toBe('waiting');
    await vi.advanceTimersByTimeAsync(800);
    expect(store.text).toBe('one two');
    expect(t.status).toBe('saved');
  });

  it('keeps typing that goes on during a slow save', async () => {
    const { store, page } = noteOf('');
    store.slow = 1000;
    const t = new Typing();
    t.open(page, '');
    type(t, 'one\n');
    await vi.advanceTimersByTimeAsync(900);
    type(t, 'one\ntwo');
    await vi.advanceTimersByTimeAsync(5000);
    expect(store.text).toBe('one\ntwo');
    expect(t.clash).toBeNull();
    expect(t.status).toBe('saved');
  });

  it('asks when something newer was written, and never overwrites it by itself', async () => {
    const { store, page } = noteOf('one');
    const t = new Typing();
    t.open(page, 'one');
    store.text = 'from the window';
    type(t, 'one mine');
    await vi.advanceTimersByTimeAsync(800);
    expect(store.text).toBe('from the window');
    expect(t.clash).toBe('from the window');
    // What is typed is kept while the question stands.
    expect(kept.list[0]?.body).toBe('one mine');
    t.keepMine();
    await vi.advanceTimersByTimeAsync(0);
    expect(store.text).toBe('one mine');
    expect(kept.list).toEqual([]);
  });

  it('keeps both when it has to go with the question unanswered', async () => {
    const { store, page } = noteOf('one');
    const t = new Typing();
    t.open(page, 'one');
    store.text = 'newer';
    type(t, 'mine');
    await t.leave();
    expect(store.text).toBe('newer\n\nmine');
    expect(kept.list).toEqual([]);
  });

  it('never says saved for text that was refused, and shows it again', async () => {
    const { store, page } = noteOf('one');
    store.fail = 'too_long';
    const t = new Typing();
    t.open(page, 'one');
    type(t, 'a very long paste');
    await t.leave();
    expect(t.status).toBe('kept');
    expect(t.problem).toContain('too long');
    expect(store.text).toBe('one');
    expect(kept.list).toMatchObject([{ place: 'note:1', body: 'a very long paste', was: 'one' }]);

    // Opened again after a lock: the words are back, and shortening them saves.
    const again = new Typing();
    again.open(page, 'one');
    expect(again.text).toBe('a very long paste');
    store.fail = null;
    type(again, 'short');
    await again.save();
    expect(store.text).toBe('short');
    expect(kept.list).toEqual([]);
  });

  it('tries again by itself when the disk was busy', async () => {
    const { store, page } = noteOf('one');
    store.fail = 'storage_error';
    const t = new Typing();
    t.open(page, 'one');
    type(t, 'one two');
    await vi.advanceTimersByTimeAsync(800);
    expect(t.status).toBe('kept');
    store.fail = null;
    await vi.advanceTimersByTimeAsync(11_000);
    expect(store.text).toBe('one two');
    expect(t.problem).toBe('');
  });

  it('shows changes made elsewhere only when nothing is being typed', async () => {
    const { store, page } = noteOf('one');
    const t = new Typing();
    t.open(page, 'one');
    store.text = 'two';
    await t.refresh();
    expect(t.text).toBe('two');
    type(t, 'two mine');
    store.text = 'three';
    await t.refresh();
    expect(t.text).toBe('two mine');
  });

  it('claims nothing once its screen has gone', async () => {
    const { page } = noteOf('one');
    const t = new Typing();
    await t.close();
    t.open(page, 'one');
    expect(drafts.open['note:1'] ?? 0).toBe(0);
  });

  it('puts the newer words first', () => {
    expect(both('newer\n', 'mine')).toBe('newer\n\nmine');
    expect(both(' ', 'mine')).toBe('mine');
  });
});
