<script module lang="ts">
  // The last "open this note" request handled, so coming back to the view doesn't redo it.
  let handledOpen = 0;
</script>

<script lang="ts">
  import { todoBoxes } from '../lib/todos';
  // Notes (r7-notes card): one list with a search box, kind filters and Include archived,
  // and the open note beside it. Notes save as you type. Archive moves a note out of the
  // way; search still finds it. Auto-archive (Settings → Notes) warns on the note first.
  // Since round 18 wiki pages and MOP templates live in the wiki: they only show here when
  // searching, marked "In the wiki", and open there. A MOP shows the ticket it's on, and opens
  // here with Read, Edit and Run (the same as its window) and a way to the ticket.
  import { untrack } from 'svelte';
  import { tabIndent } from '../lib/indent';
  import { api } from '../lib/api';
  import type { Note, NoteKind } from '../lib/api';
  import { archiveWarning, changedOn, highlight, KIND_LABEL, KINDS, snippet } from '../lib/notes';
  import { openMenu } from '../lib/menu.svelte';
  import { NEW_PROJECT, NEW_PROJECT_VALUE, newProject } from '../lib/newProject';
  import { logNoteSection } from '../lib/noteActions';
  import { app, attempt, openWiki, projectColor, projectName, words } from '../lib/store.svelte';
  import { runTickets } from '../lib/mop';
  import { mops, openMopWindow, STATUS_WORD } from '../lib/mops.svelte';
  import { goToTicket } from '../lib/ticketFind';
  import { toast } from '../lib/toast.svelte';
  import { pickMopFiles } from '../lib/mopbook.svelte';
  import { draftFor } from '../lib/drafts.svelte';
  import { NoteBoxes, notePage } from '../lib/pages.svelte';
  import { Typing, type Page } from '../lib/typing.svelte';
  import TypingState from '../components/TypingState.svelte';
  import Icon from '../components/Icon.svelte';
  import WikiLinks from '../components/WikiLinks.svelte';
  import MopRun from '../components/MopRun.svelte';
  import { sawNote } from '../lib/recent.svelte';

  let query = $state('');
  let kind = $state<NoteKind | null>(null);
  let includeArchived = $state(false);
  let notes = $state<Note[]>([]);
  let hidden = $state(0);
  let loaded = $state(false);

  /** The open note as last saved, or null while a new one hasn't been saved yet. */
  let current = $state<Note | null>(null);
  /** True while the editor shows something (a saved note or a new one). */
  let editing = $state(false);
  const boxes = new NoteBoxes();
  const draft = $derived(boxes.now);
  /** The note's text. The rest of it (title, kind, project, tags) is in `boxes`. */
  const typing = new Typing().attach();
  let titleEl: HTMLInputElement | undefined = $state();
  let bodyEl: HTMLTextAreaElement | undefined = $state();

  const projects = $derived(app.projects.filter((p) => !p.archived || p.id === draft.projectId));
  /** The kinds Notes keeps: wiki pages live in the wiki. */
  const NOTE_KINDS = KINDS.filter((k) => k !== 'page');
  /** Wiki pages and MOP templates: kept in the wiki. */
  const inWiki = (n: Note) => n.kind === 'page' || (n.kind === 'mop' && n.template);
  /** The list shown: wiki pages only when searching. */
  const shownNotes = $derived(query.trim() ? notes : notes.filter((n) => !inWiki(n)));
  /** The open note is a MOP (not a template): it opens with Read, Edit and Run. */
  const isMop = $derived(!!current && current.kind === 'mop' && !current.template);
  /** The ticket a MOP is on (the newest MOP list), by note id. */
  const mopTicket = (id: string) => mops.list.find((r) => r.mopId === id) ?? null;

  function pageOf(n: Note): Page {
    return notePage(n.id, () => n.title, boxes, (saved) => {
      if (current?.id === saved.id) current = saved;
    });
  }

  /** A new note: the first save makes it. */
  function newPage(): Page {
    return {
      place: 'note:new',
      title: () => draft.title,
      read: async () => null,
      also: () => !current && !!draft.title.trim(),
      write: async (body) => {
        const input = { ...$state.snapshot(boxes.now), body };
        if (!input.title.trim() && !body.trim()) return;
        const made = await api.createNote(input);
        // Typing may have gone on meanwhile: what differs is saved next.
        boxes.saved(input, made);
        current = made;
        typing.became(pageOf(made));
        app.changed++;
      },
    };
  }

  async function load() {
    const q = query;
    const list = await attempt(() => api.listNotes(q, kind, includeArchived));
    if (!list || q !== query) return;
    notes = list.notes;
    hidden = list.hiddenArchived;
    loaded = true;
  }

  // Changes made elsewhere (a MOP put on a ticket, a note changed in its window).
  $effect(() => {
    void app.changed;
    untrack(() => {
      if (loaded) void load();
      if (current) void refreshOpen(current.id);
    });
  });

  // Reload when the search or filters change (typing waits a moment).
  $effect(() => {
    void kind;
    void includeArchived;
    const t = setTimeout(load, query.trim() ? 120 : 0);
    return () => clearTimeout(t);
  });

  // Open a note asked for from Find or "New note".
  $effect(() => {
    const ask = app.noteOpen;
    if (ask.serial === handledOpen) return;
    handledOpen = ask.serial;
    if (ask.id) void openById(ask.id);
    else void newNote();
  });

  async function openById(id: string) {
    const n = await attempt(() => api.getNote(id));
    if (n) await select(n);
  }

  async function select(n: Note) {
    await typing.leave();
    if (inWiki(n)) {
      openWiki(n.id);
      return;
    }
    current = n;
    sawNote(n);
    boxes.show(n);
    editing = true;
    // A MOP saves inside MopRun.
    typing.open(isMop ? null : pageOf(n), n.body);
  }

  async function newNote() {
    await typing.leave();
    current = null;
    sawNote(null);
    // A new note that couldn't be made yet is still here.
    boxes.show(null, { kind: kind ?? 'jot', title: draftFor('note:new')?.title ?? '' });
    editing = true;
    typing.open(newPage(), '');
    queueMicrotask(() => titleEl?.focus());
  }

  /** The project box: a project, none, or "+ New project…" (made, then chosen). */
  async function pickProject(box: HTMLSelectElement) {
    const id = current?.id;
    if (box.value !== NEW_PROJECT_VALUE) {
      boxes.now.projectId = box.value || null;
      typing.typed();
      return;
    }
    box.value = draft.projectId ?? '';
    const made = await newProject();
    if (!made || current?.id !== id) return;
    boxes.now.projectId = made.id;
    typing.typed();
  }

  async function setArchived(n: Note, archived: boolean) {
    await typing.save();
    if (!(await attempt(() => api.setNoteArchived(n.id, archived).then(() => true)))) return;
    await refreshOpen(n.id);
    await load();
    toast(archived ? 'Archived. Search still finds it.' : 'Back with your notes.', 'Undo', () => {
      void attempt(() => api.setNoteArchived(n.id, !archived)).then(() => refreshOpen(n.id)).then(load);
    }, () => void attempt(() => api.setNoteArchived(n.id, archived)).then(() => refreshOpen(n.id)).then(load));
  }

  async function keep(n: Note) {
    if (!(await attempt(() => api.setNoteKeep(n.id, true).then(() => true)))) return;
    await refreshOpen(n.id);
    await load();
    toast("Kept. This note won't move to the archive on its own.", 'Undo', () => {
      void attempt(() => api.setNoteKeep(n.id, false)).then(() => refreshOpen(n.id)).then(load);
    });
  }

  async function letMove(n: Note) {
    if (!(await attempt(() => api.setNoteKeep(n.id, false).then(() => true)))) return;
    await refreshOpen(n.id);
    toast('This note can move to the archive on its own again.');
  }

  async function remove(n: Note) {
    await typing.save();
    if (!(await attempt(() => api.setNoteDeleted(n.id, true).then(() => true)))) return;
    if (current?.id === n.id) {
      current = null;
      editing = false;
      typing.forget();
      typing.open(null, '');
    }
    await load();
    toast('Note deleted', 'Undo', () => {
      void attempt(() => api.setNoteDeleted(n.id, false)).then(async () => {
        await load();
        await openById(n.id);
      });
    }, () => void attempt(() => api.setNoteDeleted(n.id, true)).then(load));
  }

  async function refreshOpen(id: string) {
    if (current?.id !== id) return;
    const n = await attempt(() => api.getNote(id));
    if (!n || current?.id !== id) return;
    current = n;
    boxes.follow(n);
  }

  function setKind(k: NoteKind | null) {
    kind = k;
  }

  function onListKey(e: KeyboardEvent, i: number) {
    if (e.key !== 'ArrowDown' && e.key !== 'ArrowUp') return;
    e.preventDefault();
    const next = i + (e.key === 'ArrowDown' ? 1 : -1);
    const el = document.querySelector<HTMLElement>(`[data-note="${next}"]`);
    el?.focus();
  }

</script>

<div class="notes">
  <section class="paper list" aria-label="Notes">
    <div class="top">
      <h2>Notes</h2>
      <button type="button" class="btn primary" onclick={newNote}><Icon name="plus" size={15} /> New note</button>
    </div>
    <input
      class="text-in search"
      type="search"
      placeholder="Search every note…"
      aria-label="Search notes"
      bind:value={query}
      onkeydown={(e) => {
        if (e.key === 'ArrowDown') {
          e.preventDefault();
          document.querySelector<HTMLElement>('[data-note="0"]')?.focus();
        }
      }}
    />
    <div class="filters">
      <div class="seg" role="group" aria-label="Kind">
        <button type="button" aria-pressed={kind === null} onclick={() => setKind(null)}>All</button>
        {#each NOTE_KINDS as k (k)}
          <button type="button" aria-pressed={kind === k} onclick={() => setKind(k)}>{KIND_LABEL[k]}</button>
        {/each}
      </div>
      {#if kind === 'mop'}
        <div class="mops">
          <button type="button" class="btn" onclick={() => openWiki(null)}><Icon name="book" size={15} /> Templates in the wiki</button>
          <button type="button" class="btn" onclick={pickMopFiles} title="Copy text files in; you can also drop them anywhere"><Icon name="upload" size={15} /> Add {words().mop} files…</button>
        </div>
      {/if}
      <label class="check-row arch">
        <input type="checkbox" bind:checked={includeArchived} />
        Include archived
      </label>
    </div>

    <div class="items">
      {#each shownNotes as n, i (n.id)}
        {@const run = n.kind === 'mop' && !n.template ? mopTicket(n.id) : null}
        <button
          type="button"
          class="it"
          class:archived={n.archived}
          data-note={i}
          aria-current={current?.id === n.id ? 'true' : undefined}
          style:--c={projectColor(n.projectId)}
          onclick={() => select(n)}
          onkeydown={(e) => onListKey(e, i)}
        >
          <span class="row1">
            <b>{#each highlight(n.title, query) as p, j (j)}{#if p.hit}<mark>{p.text}</mark>{:else}{p.text}{/if}{/each}</b>
            <span class="kind">{KIND_LABEL[n.kind]}</span>
            {#if inWiki(n)}<span class="kind w">In the wiki</span>{:else if n.template}<span class="kind">Template</span>{/if}
            {#if run}<span class="kind tk">{run.ticket} · {STATUS_WORD[run.status]}</span>{:else if n.kind === 'mop' && !n.template}<span class="kind soon">Not on a ticket</span>{/if}
            {#if n.archived}<span class="kind a">Archived</span>{/if}
            {#if n.archiveInDays !== null}<span class="kind soon" title={archiveWarning(n.archiveInDays)}>Moves soon</span>{/if}
          </span>
          {#if n.body.trim()}
            <span class="snip">{#each highlight(snippet(n.body, n.title, query), query) as p, j (j)}{#if p.hit}<mark>{p.text}</mark>{:else}{p.text}{/if}{/each}</span>
          {/if}
          <span class="meta">
            {changedOn(n.updatedAt, app.today)}
            {#if n.projectId}· {projectName(n.projectId)}{/if}
            {#if n.tags.length}· {n.tags.join(', ')}{/if}
          </span>
        </button>
      {/each}
      {#if hidden > 0}
        <button type="button" class="btn more" onclick={() => (includeArchived = true)}>
          {hidden} more in archived notes · show
        </button>
      {/if}
      {#if loaded && shownNotes.length === 0 && hidden === 0}
        <p class="empty-note">
          {#if query.trim()}
            Nothing matches "{query.trim()}".
          {:else if kind}
            No {KIND_LABEL[kind]} notes yet.
          {:else}
            No notes yet. Press <b>New note</b> to write one.
          {/if}
        </p>
      {/if}
    </div>
  </section>

  <section class="paper editor" aria-label="Note">
    {#if editing}
      {#if current?.archived}
        <p class="banner">
          <Icon name="archive" size={15} /> In the archive. It's out of the way, and search still finds it.
          <button type="button" class="btn" onclick={() => current && setArchived(current, false)}>Bring back</button>
        </p>
      {:else if current && current.archiveInDays !== null}
        <p class="banner warn" role="status">
          <Icon name="clock" size={15} /> {archiveWarning(current.archiveInDays)}. Editing it, or Keep, stops that.
          <button type="button" class="btn" onclick={() => current && keep(current)}>Keep</button>
        </p>
      {/if}
      {#if isMop && current}
        {@const run = mopTicket(current.id)}
        <div class="mophead">
          <span class="lbl">{KIND_LABEL.mop}</span>
          {#if run}
            <span>on</span>
            {#each runTickets(run) as t (t)}
              <button type="button" class="btn slim" title="Show {t} on the Tickets page" onclick={() => void goToTicket(t)}>
                <Icon name="ticket" size={14} />{t}
              </button>
            {/each}
          {/if}
          <span class="grow"></span>
          <button type="button" class="btn slim" title="Open it in a window of its own" onclick={() => current && openMopWindow(current.id)}>
            <Icon name="expand" size={14} />Pop out
          </button>
        </div>
        {#key current.id}
          <div class="mopbox"><MopRun id={current.id} ontitle={() => void load()} /></div>
        {/key}
      {:else}
      <input
        bind:this={titleEl}
        class="title"
        placeholder="Title (or leave blank to use the first line)"
        aria-label="Title"
        maxlength="200"
        onblur={() => void typing.save()}
        bind:value={boxes.now.title}
        oninput={() => typing.typed()}
        onkeydown={(e) => {
          if (e.key === 'Enter') {
            e.preventDefault();
            bodyEl?.focus();
          }
        }}
      />
      <div class="props">
        <label class="field">
          <span class="lbl">Kind</span>
          <select class="text-in" bind:value={boxes.now.kind} onchange={() => typing.typed()}>
            {#each NOTE_KINDS as k (k)}<option value={k}>{KIND_LABEL[k]}</option>{/each}
          </select>
        </label>
        <label class="field">
          <span class="lbl">Project</span>
          <select class="text-in" value={draft.projectId ?? ''} onchange={(e) => void pickProject(e.currentTarget)}>
            <option value="">No project</option>
            {#each projects as p (p.id)}<option value={p.id}>{p.name}</option>{/each}
            <option value={NEW_PROJECT_VALUE}>{NEW_PROJECT}</option>
          </select>
        </label>
        <label class="field grow">
          <span class="lbl">Tags</span>
          <input
            class="text-in"
            placeholder="network, guest wifi"
            bind:value={boxes.now.tags}
            oninput={() => typing.typed()}
          />
        </label>
      </div>
      <textarea
        use:tabIndent
        use:todoBoxes
        bind:this={bodyEl}
        class="body"
        placeholder="Write anything…"
        aria-label="Note"
        bind:value={typing.text}
        oninput={() => typing.typed()}
        onblur={() => void typing.save()}
      ></textarea>
      <WikiLinks text={typing.text} />
      {/if}
      <div class="foot">
        <span class="saved"><TypingState {typing} /></span>
        {#if current}
          {#if current.keep && (current.kind === 'jot' || current.kind === 'daily' || current.kind === 'meeting')}
            <button type="button" class="btn" onclick={() => current && letMove(current)} title="Let auto-archive move this note again">
              Kept · let it move
            </button>
          {/if}
          {#if current.kind === 'jot' && !current.archived}
            <button
              type="button"
              class="btn"
              title="Turn this jot into an entry: pick how long"
              onclick={async (e) => {
                const at = e.currentTarget as HTMLElement;
                await typing.save();
                if (current) openMenu(at, { sections: [logNoteSection(current, () => current && void refreshOpen(current.id).then(load))] });
              }}
            >
              <Icon name="log" size={15} />Log it as an entry
            </button>
          {/if}
          <button type="button" class="btn" onclick={() => current && setArchived(current, !current.archived)}>
            <Icon name="archive" size={15} />{current.archived ? 'Bring back' : 'Archive'}
          </button>
          <button type="button" class="btn danger" onclick={() => current && remove(current)}>
            <Icon name="trash" size={15} />Delete
          </button>
        {/if}
      </div>
    {:else}
      <div class="none">
        <p>Pick a note on the left, or start a new one.</p>
        <button type="button" class="btn primary" onclick={newNote}><Icon name="plus" size={15} /> New note</button>
        <p class="tip">Tip: <span class="kbd">Ctrl Space</span> finds notes from anywhere, archived ones too.</p>
      </div>
    {/if}
  </section>
</div>

<style>
  .notes {
    display: grid;
    grid-template-columns: minmax(280px, 380px) minmax(0, 1fr);
    gap: 14px;
    height: 100%;
    max-width: 1280px;
  }

  .list,
  .editor {
    display: flex;
    flex-direction: column;
    min-height: 0;
    padding: 14px;
    gap: 10px;
  }

  .top {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 8px;
  }

  h2 {
    margin: 0;
    font: 650 22px var(--display);
  }

  .search {
    font-size: 15px;
  }

  .filters {
    display: flex;
    flex-wrap: wrap;
    gap: 8px;
    align-items: center;
    justify-content: space-between;
  }

  .mops {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
    width: 100%;
  }

  .arch {
    font-size: 13px;
  }

  .items {
    flex: 1;
    min-height: 0;
    overflow: auto;
    display: flex;
    flex-direction: column;
    gap: 4px;
    margin: 0 -6px;
    padding: 0 6px 6px;
  }

  .it {
    text-align: left;
    border: 0;
    background: none;
    border-radius: 8px;
    padding: 8px 10px 8px 12px;
    cursor: pointer;
    display: flex;
    flex-direction: column;
    gap: 3px;
    border-left: 3px solid var(--c);
    color: inherit;
    transition: background 0.2s;
  }

  .it:hover,
  .it:focus-visible {
    background: color-mix(in srgb, var(--ink) 5%, transparent);
    outline: 0;
  }

  .it[aria-current='true'] {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .it.archived {
    opacity: 0.72;
  }

  .row1 {
    display: flex;
    align-items: baseline;
    gap: 6px;
    flex-wrap: wrap;
  }

  .row1 b {
    font-size: 14.5px;
  }

  .kind {
    font: 600 10.5px var(--mono);
    padding: 0 6px;
    border-radius: 99px;
    background: color-mix(in srgb, var(--ink) 8%, transparent);
    color: var(--ink-2);
  }

  .kind.a {
    background: color-mix(in srgb, var(--none) 22%, transparent);
  }

  .kind.w {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
  }

  .kind.tk {
    background: color-mix(in srgb, var(--ok) 14%, transparent);
    color: var(--ok);
  }

  .kind.soon {
    background: var(--warn-wash);
    color: var(--warn);
  }

  .snip {
    font-size: 13px;
    color: var(--ink-2);
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .meta {
    font-size: 12px;
    color: var(--mut);
  }

  mark {
    background: color-mix(in srgb, var(--warn) 30%, transparent);
    color: inherit;
    border-radius: 2px;
  }

  .more {
    margin: 6px 4px;
    align-self: flex-start;
  }

  .banner {
    margin: 0;
    display: flex;
    align-items: center;
    gap: 8px;
    flex-wrap: wrap;
    padding: 8px 10px;
    border-radius: 8px;
    background: color-mix(in srgb, var(--ink) 6%, transparent);
    font-size: 13.5px;
  }

  .banner.warn {
    background: var(--warn-wash);
    color: var(--warn);
  }

  .banner .btn {
    margin-left: auto;
  }

  .title {
    border: 0;
    background: none;
    outline: 0;
    font: 650 24px var(--display);
    color: var(--ink);
    padding: 4px 2px;
    border-bottom: 1px solid var(--rule);
  }

  .title:focus {
    border-bottom-color: var(--accent);
  }

  .props {
    display: flex;
    gap: 10px;
    flex-wrap: wrap;
  }

  .props .grow {
    flex: 1;
    min-width: 180px;
  }

  .body {
    flex: 1;
    min-height: 240px;
    resize: none;
    border: 1px solid var(--rule);
    border-radius: 8px;
    background: var(--paper);
    padding: 12px 14px;
    font: 15px/1.6 var(--ui);
    color: var(--ink);
    outline: 0;
  }

  .body:focus {
    box-shadow: 0 0 0 2px var(--accent);
  }

  .mophead {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 8px;
    font-size: 13px;
    color: var(--mut);
  }

  .mophead .lbl {
    font: 700 10.5px var(--ui);
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .mophead .grow {
    flex: 1;
  }

  .mopbox {
    flex: 1;
    min-height: 0;
    display: flex;
    flex-direction: column;
    border: 1px solid var(--rule);
    border-radius: 10px;
  }

  .foot {
    display: flex;
    gap: 8px;
    align-items: center;
    justify-content: flex-end;
    flex-wrap: wrap;
  }

  .saved {
    margin-right: auto;
    font-size: 12.5px;
    color: var(--mut);
  }

  .none {
    margin: auto;
    text-align: center;
    color: var(--mut);
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 12px;
  }

  .none p {
    margin: 0;
  }

  .tip {
    font-size: 12.5px;
  }

  @media (max-width: 760px) {
    .notes {
      grid-template-columns: 1fr;
      height: auto;
    }

    .items {
      max-height: 40vh;
    }
  }
</style>
