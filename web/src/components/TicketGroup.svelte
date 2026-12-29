<script lang="ts">
  import { refreshBell } from '../lib/bell.svelte';
  import { todoBoxes } from '../lib/todos';
  // The tickets of a Desk card, opened from the strip on it (round 14): a box that floats
  // over the Desk with the work first (and its days, when the same work spans several), then
  // a card per ticket. A ticket number shows once even when it's on several days' entries or
  // also in the Tickets tray (lib/workTickets.ts); it's one item, so its round tick and its
  // notepad are the same everywhere. Their time is the work's. More tickets can be attached at the
  // bottom. Esc or ✕ folds it away.
  import { api } from '../lib/api';
  import type { CanvasCard } from '../lib/api';
  import { focusNow } from '../lib/focus';
  import { dayMonth, fmtMinutes, weekdayShort } from '../lib/format';
  import { app, attempt, projectById, projectColor, refresh } from '../lib/store.svelte';
  import { applyTray } from '../lib/trayActions';
  import { responseButton } from '../lib/responses';
  import { toast } from '../lib/toast.svelte';
  import { workTickets, type WorkTicket } from '../lib/workTickets';
  import { keepBox } from '../lib/drafts.svelte';
  import { trayPage } from '../lib/pages.svelte';
  import { Typing, type Page } from '../lib/typing.svelte';
  import TypingState from './TypingState.svelte';
  import Icon from './Icon.svelte';
  import MopChip from './MopChip.svelte';
  import WikiLinks from './WikiLinks.svelte';

  let { card, onchanged, onclose }: { card: CanvasCard; onchanged: () => void; onclose: () => void } = $props();

  let open = $state<string | null>(null);
  const typing = new Typing().attach();
  let adding = $state('');

  const entry = $derived(card.entry!);
  const tickets = $derived(workTickets(card));
  const days = $derived([entry, ...card.work]);
  const stillOpen = $derived(tickets.filter((t) => !t.done).length);

  // A ticket is one item (round 15): ticking or writing on its newest place changes it
  // everywhere it appears, so the Tickets list reloads too (applyTray does it for the tray).
  async function tick(w: WorkTicket) {
    const s = w.sources[0]!;
    const set = async (done: boolean) => {
      const ok = await attempt(async () => {
        if (s.kind === 'entry') {
          await api.ticketSetDone(s.id, done);
          await refresh();
        } else applyTray(await api.traySetDone(s.id, done));
        return true;
      });
      if (ok) onchanged();
      return !!ok;
    };
    const done = !w.done;
    // Round 21: done offers a saved response for the ticket, with Undo as elsewhere.
    if ((await set(done)) && done) toast(`${w.number} is done`, 'Undo', () => void set(false), null, responseButton(w.number));
  }

  /** Open a ticket's notepad here, or fold it away. */
  async function openNote(w: WorkTicket) {
    await typing.leave();
    if (open === w.number) {
      typing.open(null, '');
      open = null;
      return;
    }
    const s = w.sources[0]!;
    const stored = await attempt(async () => {
      const page = pageFor(w.number, s);
      const text = await page.read();
      if (text !== null) typing.open(page, text);
      return text;
    });
    if (typeof stored === 'string') open = w.number;
  }

  function pageFor(number: string, s: WorkTicket['sources'][number]): Page {
    const saved = () => {
      onchanged();
      // The bell lists the to-dos in a notepad.
      void refreshBell();
    };
    if (s.kind === 'tray') {
      return trayPage(s.id, () => number, (day) => {
        if (app.tray?.date === day.date) app.tray = day;
        saved();
      });
    }
    const on = days.find((d) => d.tickets.some((t) => t.id === s.id)) ?? entry;
    return {
      place: `ticket:${s.id}`,
      title: () => number,
      read: async () => (await api.getEntry(on.id)).tickets.find((t) => t.id === s.id)?.note ?? '',
      write: async (text, was) => {
        await api.ticketSetNote(s.id, text, was);
        void refresh();
        saved();
      },
    };
  }

  // A ticket half typed at the bottom is there again the next time this opens.
  keepBox(
    () => `box:attach:${entry.id}`,
    () => adding,
    (text) => (adding = text),
  );

  async function add() {
    if (!adding.trim()) return;
    const text = adding;
    if (!(await attempt(() => api.addEntryTickets(entry.id, text).then(() => true)))) return;
    if (adding === text) adding = '';
    onchanged();
  }

  /** Take a ticket off this work: off every day's entry on the card, with Undo. A Tickets-tray
   *  ticket folded in stays in the tray (it isn't attached to an entry). */
  async function takeOff(w: WorkTicket) {
    const on = w.sources.flatMap((s) => {
      if (s.kind !== 'entry') return [];
      const d = days.find((e) => e.tickets.some((t) => t.id === s.id));
      return d && !d.isTray ? [{ ticket: s.id, entry: d.id }] : [];
    });
    if (!on.length) return;
    if (open === w.number) {
      await typing.leave();
      typing.open(null, '');
      open = null;
    }
    const ok = await attempt(async () => {
      for (const o of on) await api.removeTicket(o.ticket);
      return true;
    });
    await refresh();
    onchanged();
    if (!ok) return;
    toast(`Took ${w.number} off ${entry.description || 'the entry'}`, 'Undo', () => {
      void attempt(() => Promise.all(on.map((o) => api.addEntryTickets(o.entry, w.number))))
        .then(refresh)
        .then(onchanged);
    });
  }

  /** True when the ticket is on one of the card's entries (not only in the Tickets tray). */
  const onEntry = (w: WorkTicket) => w.sources.some((s) => s.kind === 'entry') && !entry.isTray;

  async function close() {
    await typing.leave();
    onclose();
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      e.stopPropagation();
      void close();
    }
  }}
/>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section
  class="group paper"
  aria-label="Tickets on {entry.description || 'this entry'}"
  onpointerdown={(e) => e.stopPropagation()}
  ondblclick={(e) => e.stopPropagation()}
  onwheel={(e) => e.stopPropagation()}
>
  <header>
    <span class="head">{tickets.length} ticket{tickets.length === 1 ? '' : 's'}{stillOpen ? ` · ${stillOpen} still open` : ''}</span>
    <button type="button" class="x" aria-label="Close" onclick={() => void close()}><Icon name="x" size={14} /></button>
  </header>
  <div class="grid">
    <div class="sq parent" style:--c={projectColor(entry.projectId)}>
      <span class="kind">Entry · {fmtMinutes(card.workMinutes ?? entry.minutes)}</span>
      <span class="title">{entry.description || 'Untitled'}</span>
      <span class="sub">{projectById(entry.projectId)?.name ?? 'No project'}</span>
      {#if card.work.length}
        <span class="days">
          {#each days as d (d.id)}
            <button type="button" class="day" title="Open this day's entry" onclick={() => (app.drawer = d.id)}>
              {d.date === app.today ? 'Today' : `${weekdayShort(d.date)} ${dayMonth(d.date)}`} · {fmtMinutes(d.minutes)}
            </button>
          {/each}
        </span>
      {/if}
    </div>
    {#each tickets as t (t.number)}
      <div class="sq" class:still={!t.done} class:opened={open === t.number} style:--c={projectColor(entry.projectId)}>
        <span class="top">
          <button
            type="button"
            class="tick"
            class:done={t.done}
            aria-pressed={t.done}
            title={t.done ? 'Done. Click if it is still open.' : 'Still open. Click when it is done.'}
            aria-label={t.done ? `${t.number} is done; mark it still open` : `${t.number} is still open; mark it done`}
            onclick={() => void tick(t)}
          >
            {#if t.done}<Icon name="check" size={11} />{/if}
          </button>
          <span class="num mono">{t.number}</span>
          {#if !t.done}<span class="tag">Still open</span>{/if}
          <MopChip ticket={t.number} title={entry.description} offer />
          {#if onEntry(t)}
            <button
              type="button"
              class="off"
              class:pushed={t.done}
              title="Take {t.number} off this entry"
              aria-label="Take {t.number} off this entry"
              onclick={() => void takeOff(t)}
            ><Icon name="x" size={12} /></button>
          {/if}
        </span>
        {#if open === t.number}
          <textarea
            class="pad"
            bind:value={typing.text}
            use:focusNow
            use:todoBoxes
            rows="4"
            placeholder={t.done ? 'A few words…' : 'Still open: what is left?'}
            aria-label="Notepad for {t.number}"
            oninput={() => typing.typed()}
            onblur={() => void typing.save()}
          ></textarea>
          <WikiLinks text={typing.text} />
          <TypingState {typing} />
        {:else}
          <button type="button" class="note" class:muted={!t.note} onclick={() => openNote(t)} title="Open its notepad">
            {t.note?.split('\n')[0] ?? 'Click for its notepad'}
          </button>
        {/if}
      </div>
    {/each}
  </div>
  <input
    class="text-in add"
    bind:value={adding}
    placeholder="+ Attach tickets (paste one or many)"
    aria-label="Attach tickets to {entry.description || 'this entry'}"
    autocomplete="off"
    spellcheck="false"
    onkeydown={(e) => {
      if (e.key === 'Enter') {
        e.preventDefault();
        void add();
      }
    }}
  />
</section>

<style>
  .group {
    position: absolute;
    width: 480px;
    max-height: 420px;
    overflow: auto;
    padding: 10px 12px 12px;
    border-radius: 12px;
    box-shadow: var(--lift);
    display: flex;
    flex-direction: column;
    gap: 8px;
    cursor: default;
    user-select: none;
    animation: pop calc(0.22s * var(--m)) var(--spring);
  }

  @keyframes pop {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
  }

  header {
    display: flex;
    align-items: center;
    justify-content: space-between;
  }

  .head {
    font: 700 11px var(--ui);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--mut);
  }

  .x {
    width: 26px;
    height: 26px;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--ink-2);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .x:hover {
    background: color-mix(in srgb, var(--ink) 8%, transparent);
  }

  .grid {
    display: grid;
    grid-template-columns: 1fr 1fr;
    gap: 8px;
  }

  .sq {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 8px 10px 9px;
    border-radius: 5px;
    border-top: 3px solid var(--c);
    background: var(--paper);
    box-shadow: var(--shadow);
    min-height: 64px;
  }

  .sq.parent {
    background: color-mix(in srgb, var(--c) 8%, var(--paper));
  }

  .days {
    display: flex;
    flex-wrap: wrap;
    gap: 4px;
    margin-top: 2px;
  }

  .day {
    border: 1px solid var(--rule);
    border-radius: 8px;
    padding: 1px 7px;
    background: var(--paper);
    font: 600 11px var(--ui);
    color: var(--ink-2);
    cursor: pointer;
  }

  .day:hover {
    border-color: var(--accent);
  }

  .sq.still {
    border-top-color: var(--warn);
  }

  .sq.opened {
    grid-column: 1 / -1;
  }

  .kind,
  .tag {
    font: 700 10px var(--ui);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--mut);
  }

  .tag {
    color: var(--warn);
    margin-left: auto;
  }

  .title {
    font-weight: 600;
    font-size: 13.5px;
  }

  .sub {
    font-size: 12px;
    color: var(--mut);
  }

  .top {
    display: flex;
    align-items: center;
    gap: 7px;
  }

  .num {
    font-weight: 700;
    font-size: 12.5px;
  }

  .off {
    width: 22px;
    height: 22px;
    padding: 0;
    flex: none;
    border: 0;
    border-radius: 6px;
    background: none;
    color: var(--mut);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .off.pushed {
    margin-left: auto;
  }

  .off:hover,
  .off:focus-visible {
    background: color-mix(in srgb, var(--bad) 14%, transparent);
    color: var(--bad);
  }

  .tick {
    width: 18px;
    height: 18px;
    padding: 0;
    flex: none;
    border-radius: 50%;
    border: 2px dashed var(--warn);
    background: none;
    color: #fff;
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .tick.done {
    border: 2px solid var(--ok);
    background: var(--ok);
  }

  .tick:hover {
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ok) 20%, transparent);
  }

  .note {
    border: 0;
    background: none;
    padding: 0;
    text-align: left;
    font: 12.5px var(--ui);
    color: var(--ink);
    cursor: text;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .note.muted {
    color: var(--mut);
    font-style: italic;
  }

  .pad {
    width: 100%;
    resize: vertical;
    border: 1px solid var(--rule);
    border-radius: 6px;
    padding: 6px 8px;
    font: 13px/1.5 var(--ui);
    background: var(--paper);
    color: var(--ink);
    user-select: text;
  }

  .add {
    user-select: text;
  }

  @media (prefers-reduced-motion: reduce) {
    .group {
      animation: none;
    }
  }
</style>
