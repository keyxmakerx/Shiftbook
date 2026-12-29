// The notepads and notes there are, for the one way to save (typing.svelte.ts): how each is
// read again and written.
import { api } from './api';
import type { Entry, Note, NoteChanges, TrayDay } from './api';
import { app } from './store.svelte';
import type { Page } from './typing.svelte';

export function entryPage(id: string, title: () => string, saved: (e: Entry) => unknown): Page {
  return {
    place: `entry:${id}`,
    title,
    read: async () => (await api.getEntry(id)).notes ?? '',
    write: async (text, was) => {
      saved(await api.setEntryNotes(id, text, was));
      app.changed++;
    },
  };
}

export function trayPage(id: string, title: () => string, saved: (day: TrayDay) => unknown): Page {
  return {
    place: `tray:${id}`,
    title,
    read: async () => {
      const t = await api.trayItem(id);
      return t ? (t.note ?? '') : null;
    },
    write: async (text, was) => {
      saved(await api.traySetNote(id, text, was));
      app.changed++;
    },
  };
}

/** The boxes beside a note's text. */
export type Boxes = Required<Omit<NoteChanges, 'body'>>;

function boxesOf(n: Note): Boxes {
  return { kind: n.kind, title: n.title, projectId: n.projectId, tags: n.tags.join(', ') };
}

/**
 * A note's title, kind, project and tags as a screen shows them. Only what was changed here is
 * sent, and a box nobody is changing here follows changes made elsewhere. What was sent can
 * differ from what is stored (spaces are trimmed, tags tidied), so both are remembered.
 */
export class NoteBoxes {
  now = $state<Boxes>({ kind: 'jot', title: '', projectId: null, tags: '' });
  #sent: Boxes = { ...this.now };
  #stored: Boxes = { ...this.now };

  /** Show a note's boxes, or for a note not made yet, `start`. */
  show(n: Note | null, start: Partial<Boxes> = {}): void {
    const all = n ? boxesOf(n) : { kind: 'jot' as const, title: '', projectId: null, tags: '', ...start };
    this.now = { ...all };
    this.#sent = { ...all };
    this.#stored = { ...all };
  }

  changed(): Partial<Boxes> {
    const now = $state.snapshot(this.now);
    return Object.fromEntries(Object.entries(now).filter(([k, v]) => v !== this.#sent[k as keyof Boxes]));
  }

  /** `sent` was stored, giving `n`. */
  saved(sent: Partial<Boxes>, n: Note): void {
    this.#sent = { ...this.#sent, ...sent };
    this.#stored = boxesOf(n);
  }

  /** The note as it is stored now. */
  follow(n: Note): void {
    const stored = boxesOf(n);
    const news = Object.entries(stored).filter(([key, v]) => {
      const k = key as keyof Boxes;
      return v !== this.#stored[k] && this.now[k] === this.#sent[k];
    });
    this.#stored = stored;
    if (!news.length) return;
    this.now = { ...this.now, ...Object.fromEntries(news) };
    this.#sent = { ...this.#sent, ...Object.fromEntries(news) };
  }

  /** A title left empty goes back to the one it had. */
  fillTitle(): void {
    if (!this.now.title.trim()) this.now.title = this.#sent.title = this.#stored.title;
  }
}

/** A note's text, and the boxes beside it when the screen has any. */
export function notePage(id: string, title: () => string, boxes: NoteBoxes | null, saved: (n: Note) => unknown): Page {
  const store = async (changes: Partial<Boxes>, body?: { text: string; was: string }) => {
    const n = await (body ? api.updateNote(id, { ...changes, body: body.text }, body.was) : api.updateNote(id, changes));
    boxes?.saved(changes, n);
    saved(n);
    app.changed++;
  };
  return {
    place: `note:${id}`,
    title,
    read: async () => (await api.getNote(id)).body,
    also: () => !!boxes && Object.keys(boxes.changed()).length > 0,
    write: async (text, was) => {
      const changes = boxes?.changed() ?? {};
      // Text that didn't change isn't sent, so a new title never meets newer text.
      if (text === was) return store(changes);
      try {
        await store(changes, { text, was });
      } catch (e) {
        // The text was refused; the rest needn't wait for it.
        if (Object.keys(changes).length) await store(changes).catch(() => undefined);
        throw e;
      }
    },
  };
}

/** The day's Daily note, made the first time something is typed. `start` is what an unwritten
 *  one shows: nothing newer than that has been written as long as there is no note. */
export function dailyPage(day: string, start: string, id: string | null, saved: (n: Note | null) => unknown = () => undefined): Page {
  return {
    place: id ? `note:${id}` : `daily:${day}`,
    title: () => `the note for ${day}`,
    read: async () => (await api.dailyNote(day))?.body ?? start,
    write: async (text, was) => {
      saved(await api.saveDailyNote(day, text, was));
      app.changed++;
    },
  };
}
