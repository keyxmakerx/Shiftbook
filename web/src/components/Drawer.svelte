<script lang="ts">
  import { todoBoxes } from '../lib/todos';
  // The slide-out details drawer for one entry: title, hours stepper, project pills,
  // category, timesheet code, tickets (multi-paste), notes and every custom field that
  // applies to entries.
  // Changes save as you go. Click outside, Esc or Done closes it.
  import { untrack } from 'svelte';
  import { api } from '../lib/api';
  import type { CodeSource, CustomValue, Entry, EntryChanges, ResolvedCode } from '../lib/api';
  import { fmtMinutes, longDay } from '../lib/format';
  import { copyText } from '../lib/protection.svelte';
  import { countTo } from '../lib/motion';
  import { app, attempt, flashEntry, projectColor, putEntry, refresh } from '../lib/store.svelte';
  import { NEW_PROJECT, newProject } from '../lib/newProject';
  import { toast } from '../lib/toast.svelte';
  import { trapTab } from '../lib/trap';
  import { keepBox } from '../lib/drafts.svelte';
  import { entryPage } from '../lib/pages.svelte';
  import { Typing } from '../lib/typing.svelte';
  import TypingState from './TypingState.svelte';
  import Icon from './Icon.svelte';
  import WikiLinks from './WikiLinks.svelte';
  import TicketChip from './TicketChip.svelte';
  import CodeSelect from './CodeSelect.svelte';
  import { refreshRepeating, repeating } from '../lib/repeating.svelte';

  // An entry from another day (a Desk card from earlier in the week) isn't in the day's list:
  // it's fetched and kept here while the drawer shows it.
  let other = $state<Entry | null>(null);
  const entry = $derived(
    app.entries.find((e) => e.id === app.drawer) ?? (other && other.id === app.drawer ? other : null),
  );
  $effect(() => {
    const id = app.drawer;
    if (!id || other?.id === id || app.entries.some((e) => e.id === id)) return;
    void attempt(() => api.getEntry(id)).then((e) => {
      if (e && app.drawer === id) other = e;
    });
  });

  /** Show a change: in the day's list, or here for another day's entry. */
  function put(updated: Entry) {
    putEntry(updated);
    if (other?.id === updated.id) other = updated;
  }
  const open = $derived(entry !== null);
  const fields = $derived(app.fields.filter((f) => f.appliesTo === 'entry' && !f.hidden));
  // Repeating things hold work too (round 15); a tray roll-up belongs to a project or nothing.
  const homes = $derived(
    entry && !entry.isTray ? repeating.items.filter((r) => r.state !== 'inactive' || r.id === entry.recurringId) : [],
  );

  let title = $state('');
  /** The stored name `title` started from. */
  let titleWas = '';
  const typing = new Typing().attach();
  let ticketText = $state('');
  let categories = $state<string[]>([]);
  let values = $state<Record<string, string>>({});
  let links = $state<Record<string, string | null>>({});
  let loadedFor = '';
  let shown = $state(0);
  let shownFrom = 0;
  let titleEl: HTMLInputElement | undefined = $state();
  // "✓ Saved" shows for a moment after the name changes (round 15).
  let nameSaved = $state(false);
  let nameSavedTimer: ReturnType<typeof setTimeout> | undefined;

  /** Show the entry's notepad; what was typed for the one before is saved first. */
  async function openPad(e: Entry) {
    await typing.leave();
    if (loadedFor !== e.id) return;
    const page = entryPage(e.id, () => e.description || 'an entry', put);
    typing.open(page, e.notes ?? '');
  }

  // A ticket half typed is there again the next time this entry is open.
  keepBox(
    () => (entry ? `box:tickets:${entry.id}` : null),
    () => ticketText,
    (text) => (ticketText = text),
  );

  async function saveName() {
    const e = entry;
    if (!e || title === e.description) return;
    if (!title.trim()) {
      title = e.description;
      return;
    }
    if (!(await save({ description: title.trim() }))) return;
    nameSaved = true;
    clearTimeout(nameSavedTimer);
    nameSavedTimer = setTimeout(() => (nameSaved = false), 2000);
  }

  $effect(() => {
    const e = entry;
    if (!e) return;
    if (loadedFor === e.id) {
      // Renamed somewhere else (an undo, say): show it, unless a new name is being typed here.
      // A stale name left in the box would be saved over it on the way out.
      if (e.description !== titleWas && untrack(() => title) === titleWas) title = e.description;
      titleWas = e.description;
      return;
    }
    loadedFor = e.id;
    title = titleWas = e.description;
    void openPad(e);
    values = {};
    links = {};
    void attempt(() => api.listCustomValues(e.id)).then((list) => setValues(list ?? []));
    void attempt(() => api.categoryCodes()).then((list) => (categories = (list ?? []).map((c) => c.category)));
    if (repeating.items.length === 0) void refreshRepeating();
    queueMicrotask(() => titleEl?.focus());
  });

  $effect(() => {
    if (open || !loadedFor) return;
    loadedFor = '';
    void typing.leave().then(() => {
      if (!loadedFor) typing.open(null, '');
    });
  });

  // The code the entry gets when none is chosen on it; follows the project and category.
  let usual = $state<ResolvedCode | null>(null);
  $effect(() => {
    const e = entry;
    void app.prefs?.ticketsCode;
    if (!e || app.codes.length === 0) return;
    const { id, projectId, recurringId, category } = e;
    void attempt(() => api.usualCode(id, projectId, recurringId, category)).then((u) => {
      if (u && app.drawer === id) usual = u;
    });
  });

  const FROM: Record<CodeSource, string> = {
    entry: 'chosen here',
    target: 'from the project',
    kind: "from its repeating thing's kind",
    category: 'from the category',
    tickets: 'from your Tickets code',
    unassigned: 'none yet',
  };

  function codeName(id: string | null): string {
    const c = app.codes.find((x) => x.id === id);
    return c ? (c.area ? `${c.area} › ${c.code}` : c.code) : 'Unassigned';
  }

  const usualText = $derived.by(() => {
    if (!usual) return 'Use the usual code';
    if (!usual.code) return 'Use the usual code (none yet, so Unassigned)';
    const from = usual.source === 'target' && !entry?.projectId ? 'from its repeating thing' : FROM[usual.source];
    return `Use the usual code (${codeName(usual.code)}, ${from})`;
  });

  $effect(() => {
    const to = entry?.minutes ?? 0;
    return countTo(shownFrom, to, (v) => {
      shown = v;
      shownFrom = v;
    });
  });

  function setValues(list: CustomValue[]) {
    const v: Record<string, string> = {};
    const l: Record<string, string | null> = {};
    for (const item of list) {
      v[item.fieldId] = item.value;
      l[item.fieldId] = item.link;
    }
    values = v;
    links = l;
  }

  async function save(change: EntryChanges): Promise<boolean> {
    const e = entry;
    if (!e) return false;
    const updated = await attempt(() => api.updateEntry(e.id, change));
    if (!updated) return false;
    put(updated);
    void refresh();
    return true;
  }

  /** "+ New project…": make one and file this entry under it. */
  async function addProject() {
    const e = entry;
    if (!e) return;
    const made = await newProject();
    if (!made) return;
    const updated = await attempt(() => api.updateEntry(e.id, { projectId: made.id, recurringId: null }));
    if (!updated) return;
    put(updated);
    void refresh();
  }

  async function step(delta: number) {
    const e = entry;
    if (!e) return;
    const updated = await attempt(() => api.addEntryMinutes(e.id, delta));
    if (!updated) return;
    put(updated);
    flashEntry(updated.id);
    void refresh();
  }

  async function addTickets(text: string) {
    const e = entry;
    if (!e || !text.trim()) return;
    const updated = await attempt(() => api.addEntryTickets(e.id, text));
    if (!updated) return;
    const added = updated.tickets.length - e.tickets.length;
    put(updated);
    ticketText = '';
    toast(added > 0 ? `Added ${added} ticket${added === 1 ? '' : 's'}` : 'Those tickets are already on this entry.');
  }

  async function removeTicket(id: string, number: string) {
    const updated = await attempt(() => api.removeTicket(id));
    if (!updated) return;
    put(updated);
    toast(`Removed ${number}`, 'Undo', () => {
      void attempt(() => api.addEntryTickets(updated.id, number)).then((u) => u && put(u));
    });
  }

  async function setField(fieldId: string, value: string) {
    const e = entry;
    if (!e) return;
    const stored = await attempt(() => api.setCustomValue(fieldId, e.id, value));
    if (stored === undefined) return;
    values[fieldId] = stored;
    const list = await attempt(() => api.listCustomValues(e.id));
    if (list) setValues(list);
  }

  async function remove() {
    const e = entry;
    if (!e) return;
    const ok = await attempt(async () => {
      await api.deleteEntry(e.id);
      return true;
    });
    if (!ok) return;
    app.drawer = null;
    await refresh();
    toast(`Deleted “${e.description || 'the entry'}”`, 'Undo', () => {
      void attempt(() => api.restoreEntry(e.id)).then(refresh);
    }, () => void attempt(() => api.deleteEntry(e.id)).then(refresh));
  }

  function close() {
    app.drawer = null;
  }
  let drawerEl: HTMLElement | undefined = $state();
</script>

<div class="dscrim" class:on={open} onclick={close} aria-hidden="true"></div>
<svelte:window onkeydown={(e) => open && !e.defaultPrevented && trapTab(e, drawerEl)} />
<aside bind:this={drawerEl} class="paper drawer" class:on={open} aria-label="Entry details" aria-hidden={!open} style:--c={projectColor(entry?.projectId)}>
  {#if entry}
    {#key entry.id}
      <button class="x" type="button" aria-label="Close" onclick={close}><Icon name="x" size={18} /></button>
      <span class="lbl rise" style:--i={0}>{longDay(entry.date)}{entry.isTray ? ' · adds up the day’s tickets' : ''}</span>

      <div class="field rise" style:--i={1}>
        <label class="lbl" for="dr-title">Name</label>
        <div class="namerow">
          <input
            id="dr-title"
            class="text-in"
            bind:this={titleEl}
            bind:value={title}
            onblur={() => void saveName()}
            onkeydown={(e) => e.key === 'Enter' && (e.currentTarget as HTMLInputElement).blur()}
          />
          <button class="pen" type="button" aria-label="Rename" title="Rename" onclick={() => titleEl?.select()}>✎</button>
        </div>
        {#if nameSaved}<p class="saved" role="status">✓ Saved</p>{/if}
      </div>

      <div class="field rise" style:--i={2}>
        <span class="lbl">Time</span>
        <div class="step">
          <button class="hbtn" type="button" disabled={entry.isTray || entry.minutes === 0} onclick={() => step(-15)}>−15m</button>
          <span class="big mono" aria-live="polite">{fmtMinutes(shown)}</span>
          <button class="hbtn" type="button" disabled={entry.isTray} onclick={() => step(15)}>+15m</button>
          <button class="hbtn" type="button" disabled={entry.isTray} onclick={() => step(60)}>+1h</button>
        </div>
        {#if entry.isTray}<p class="note">These minutes add up the day's tickets. Change them there.</p>{/if}
      </div>

      <div class="field rise" style:--i={3}>
        <span class="lbl">{homes.length ? 'Belongs to' : 'Project'}</span>
        {#if homes.length}<span class="grp">Projects</span>{/if}
        <div class="pills">
          {#each app.projects.filter((p) => !p.archived || p.id === entry.projectId) as p (p.id)}
            <button
              type="button"
              style:--c={p.color ?? 'var(--none)'}
              aria-pressed={p.id === entry.projectId}
              onclick={() => save({ projectId: p.id, recurringId: null })}
            >
              {p.name}
            </button>
          {/each}
          <button
            type="button"
            style:--c="var(--none)"
            aria-pressed={entry.projectId === null && entry.recurringId === null}
            onclick={() => save({ projectId: null, recurringId: null })}
          >
            No project
          </button>
          <button type="button" class="new-proj" style:--c="var(--none)" onclick={() => void addProject()}>{NEW_PROJECT}</button>
        </div>
        {#if homes.length}
          <span class="grp rep-grp">Repeating</span>
          <div class="pills">
            {#each homes as r (r.id)}
              <button
                type="button"
                class="rep"
                style:--c="var(--rep)"
                aria-pressed={r.id === entry.recurringId}
                onclick={() => save({ projectId: null, recurringId: r.id })}
              >
                <Icon name="repeat" size={13} />
                {r.name}
              </button>
            {/each}
          </div>
        {/if}
      </div>

      <div class="field rise" style:--i={4}>
        <label class="lbl" for="dr-cat">Category</label>
        <select
          id="dr-cat"
          class="text-in"
          value={entry.category ?? ''}
          onchange={(e) => save({ category: (e.currentTarget as HTMLSelectElement).value || null })}
        >
          <option value="">None</option>
          {#each categories as c (c)}<option value={c}>{c}</option>{/each}
        </select>
      </div>

      {#if app.codes.length > 0}
        <div class="field rise" style:--i={4}>
          <span class="lbl">Timesheet code · {entry.timesheetCodeId ? 'chosen for this entry' : usualText.includes('none yet') ? 'none yet' : 'the usual one'}</span>
          <CodeSelect
            value={entry.timesheetCodeId}
            label="Timesheet code"
            empty={usualText}
            onchange={(id) => save({ timesheetCodeId: id })}
          />
        </div>
      {/if}

      <div class="field rise" style:--i={5}>
        <span class="lbl">Tickets · paste several at once</span>
        <div class="pills">
          {#each entry.tickets as t (t.id)}
            <TicketChip
              number={t.number}
              links={t.links}
              color={projectColor(entry.projectId)}
              onRemove={entry.isTray ? null : () => void removeTicket(t.id, t.number)}
              showRemove
            />
          {:else}
            <span class="note">No tickets yet.</span>
          {/each}
        </div>
        {#if !entry.isTray}
          <input
            class="text-in"
            bind:value={ticketText}
            placeholder="INC0045700, INC0045701 then Enter"
            aria-label="Add tickets"
            onkeydown={(e) => {
              if (e.key === 'Enter') {
                e.preventDefault();
                void addTickets(ticketText);
              }
            }}
            onpaste={(e) => {
              const pasted = e.clipboardData?.getData('text') ?? '';
              if (/[\n,;\t]/.test(pasted.trim())) {
                e.preventDefault();
                void addTickets(ticketText + ' ' + pasted);
              }
            }}
          />
        {/if}
      </div>

      <div class="field rise" style:--i={6}>
        <label class="lbl" for="dr-notes">Notepad</label>
        <textarea
          id="dr-notes"
          use:todoBoxes
          class="text-in"
          rows="3"
          bind:value={typing.text}
          oninput={() => typing.typed()}
          onblur={() => void typing.save()}
        ></textarea>
        <TypingState {typing} />
        <WikiLinks text={typing.text} />
      </div>

      {#each fields as f, i (f.id)}
        <div class="field rise" style:--i={7 + i}>
          <label class="lbl" for="cf-{f.id}">{f.name}</label>
          {#if f.kind === 'choice'}
            <select
              id="cf-{f.id}"
              class="text-in"
              value={values[f.id] ?? ''}
              onchange={(e) => setField(f.id, (e.currentTarget as HTMLSelectElement).value)}
            >
              <option value="">—</option>
              {#each f.options as o (o)}<option value={o}>{o}</option>{/each}
            </select>
          {:else}
            <div class="with-copy">
              <input
                id="cf-{f.id}"
                class="text-in"
                inputmode={f.kind === 'number' ? 'decimal' : 'text'}
                value={values[f.id] ?? ''}
                placeholder={f.kind === 'link' ? (f.ticketPrefix ? `${f.ticketPrefix}123` : 'Key or text') : ''}
                onchange={(e) => setField(f.id, (e.currentTarget as HTMLInputElement).value)}
              />
              {#if f.kind === 'link' && links[f.id]}
                <button
                  type="button"
                  class="btn"
                  title={links[f.id] ?? ''}
                  onclick={() => copyText(links[f.id] ?? '').then((ok) => toast(ok ? 'Copied the link' : "Couldn't copy here."))}
                >
                  <Icon name="link" size={14} /> Copy link
                </button>
              {/if}
            </div>
          {/if}
        </div>
      {/each}

      <div class="foot rise" style:--i={8 + fields.length}>
        <button class="btn danger" type="button" onclick={remove}><Icon name="trash" size={14} /> Delete</button>
        <button class="btn primary" type="button" onclick={close}>Done</button>
      </div>
    {/key}
  {/if}
</aside>

<style>
  .namerow {
    display: flex;
    gap: 8px;
    align-items: center;
  }

  .namerow input {
    flex: 1;
    min-width: 0;
  }

  .pen {
    flex: none;
    border: 1px solid var(--rule);
    background: var(--paper);
    border-radius: 6px;
    padding: 2px 8px;
    font-size: 14px;
    color: var(--mut);
    cursor: pointer;
  }

  .pen:hover {
    color: var(--accent);
    border-color: var(--accent);
  }

  .saved {
    margin: 4px 0 0;
    font-size: 12px;
    font-weight: 600;
    color: var(--ok);
  }

  .dscrim {
    position: fixed;
    inset: 0;
    z-index: 30;
    background: color-mix(in srgb, var(--desk) 35%, transparent);
    backdrop-filter: blur(2px);
    -webkit-backdrop-filter: blur(2px);
    opacity: 0;
    pointer-events: none;
    transition: opacity 0.3s;
  }

  .dscrim.on {
    opacity: 1;
    pointer-events: auto;
  }

  .drawer {
    position: fixed;
    z-index: 31;
    top: 10px;
    bottom: 10px;
    right: 10px;
    width: min(410px, calc(100% - 20px));
    padding: 20px 20px 16px;
    display: flex;
    flex-direction: column;
    gap: 14px;
    overflow: auto;
    transform: translateX(calc(100% + 30px)) rotate(1.5deg);
    transition: transform calc(0.5s * var(--m)) var(--spring);
    box-shadow: var(--lift);
    border-top: 4px solid var(--c, var(--accent));
    visibility: hidden;
  }

  .drawer.on {
    transform: none;
    visibility: visible;
  }

  .drawer:not(.on) {
    transition:
      transform calc(0.4s * var(--m)) var(--ease),
      visibility 0s calc(0.4s * var(--m));
  }

  .drawer .rise {
    animation-delay: calc(var(--i, 0) * 40ms + 120ms);
  }

  .x {
    position: absolute;
    right: 12px;
    top: 12px;
    border: 0;
    background: none;
    cursor: pointer;
    color: var(--mut);
    padding: 4px;
    border-radius: 6px;
  }

  .x:hover {
    color: var(--ink);
  }

  #dr-title {
    font: 650 20px var(--display);
  }

  .step {
    display: flex;
    gap: 6px;
    align-items: center;
  }

  .step .big {
    font: 700 24px var(--mono);
    min-width: 70px;
    text-align: center;
  }

  .note {
    margin: 0;
    font-size: 12.5px;
    color: var(--mut);
  }

  .pills {
    display: flex;
    gap: 6px;
    flex-wrap: wrap;
    align-items: center;
  }

  .pills button {
    border: 1.5px solid color-mix(in srgb, var(--c) 45%, transparent);
    background: none;
    border-radius: 99px;
    padding: 3px 10px;
    cursor: pointer;
    font-size: 12.5px;
    color: var(--ink);
    transition:
      background 0.25s,
      color 0.25s;
  }

  .pills button.new-proj {
    border-style: dashed;
    color: var(--mut);
  }

  .pills button.rep {
    display: inline-flex;
    align-items: center;
    gap: 5px;
  }

  .grp {
    display: block;
    margin: 6px 0 4px;
    font-size: 11px;
    color: var(--mut);
  }

  .rep-grp {
    color: var(--rep);
  }

  .pills button[aria-pressed='true'] {
    background: var(--c);
    color: #fff;
    border-color: var(--c);
  }

  textarea {
    resize: vertical;
    font: 13.5px/1.6 var(--ui);
  }

  .with-copy {
    display: flex;
    gap: 6px;
  }

  .with-copy input {
    flex: 1;
  }

  .foot {
    display: flex;
    gap: 8px;
    margin-top: auto;
    justify-content: space-between;
  }
</style>
