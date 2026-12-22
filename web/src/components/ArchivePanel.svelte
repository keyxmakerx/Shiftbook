<script lang="ts">
  // What's in the Archive, newest first. Drop a card or the Done today pile on the open panel to
  // put it away too, as on the Archive button. Drag its title bar to move it out of the way. Put
  // back brings a card onto the Desk where you're looking; Open opens it.
  import { api } from '../lib/api';
  import type { CanvasCard } from '../lib/api';
  import { fmtMinutes } from '../lib/format';
  import { KIND_LABEL } from '../lib/notes';
  import { untrack } from 'svelte';
  import { openBoard } from '../lib/boards.svelte';
  import { app, attempt, openNote } from '../lib/store.svelte';
  import { openWindow } from '../lib/windows.svelte';
  import { dragButton } from '../lib/rightDrag';
  import Icon from './Icon.svelte';

  let {
    count,
    putBack,
    onclose,
    onchanged,
    dropping = false,
    shift = $bindable({ x: 0, y: 0 }),
  }: {
    /** How many things are in it. */
    count: number;
    /** Something is being dragged over it (dropping puts it away). */
    dropping?: boolean;
    /** How far it was dragged from its usual spot, in pixels. */
    shift?: { x: number; y: number };
    /** Where a card put back lands (canvas units). */
    putBack: () => { x: number; y: number };
    onclose: () => void;
    /** Something moved in or out; the Desk reloads. */
    onchanged: () => void;
  } = $props();

  let cards = $state<CanvasCard[] | null>(null);
  async function load() {
    cards = (await attempt(() => api.canvasArchived())) ?? [];
  }

  // Loads on opening, and again when the count or anything else changes.
  $effect(() => {
    void count;
    void app.changed;
    untrack(() => void load());
  });

  function title(c: CanvasCard): { kind: string; text: string } {
    if (c.entry) return { kind: `Entry · ${fmtMinutes(c.entry.minutes)}`, text: c.entry.description || 'Untitled' };
    if (c.tray) return { kind: `Ticket · ${fmtMinutes(c.tray.item.minutes)}`, text: c.tray.item.ticket };
    if (c.note) return { kind: `${KIND_LABEL[c.note.kind]} note`, text: c.note.title };
    return { kind: 'Inbox scrap', text: c.inbox?.text ?? '' };
  }

  async function back(c: CanvasCard) {
    const at = putBack();
    // An archived note comes out of the archive first.
    if (c.note?.archived && !(await attempt(() => api.setNoteArchived(c.note!.id, false).then(() => true)))) return;
    if (await attempt(() => api.canvasUnarchive({ kind: c.kind, id: c.id }, at).then(() => true))) onchanged();
  }

  function open(c: CanvasCard) {
    if (c.entry) app.drawer = c.entry.id;
    else if (c.note) openNote(c.note.id);
    else if (c.tray) openWindow('tray', c.tray.item.id);
  }

  /** Drag the title bar to move the panel (buttons keep their clicks). */
  function moveStart(e: PointerEvent) {
    if (!dragButton(e) || (e.target as HTMLElement).closest('button')) return;
    e.preventDefault();
    const target = e.currentTarget as HTMLElement;
    const start = { x: e.clientX - shift.x, y: e.clientY - shift.y };
    target.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => {
      // Keep the title bar on screen.
      const x = Math.max(-180, Math.min(window.innerWidth - 300, m.clientX - start.x));
      const y = Math.max(-10, Math.min(window.innerHeight - 160, m.clientY - start.y));
      shift = { x, y };
    };
    const up = () => {
      target.removeEventListener('pointermove', move);
      target.removeEventListener('pointerup', up);
      target.removeEventListener('pointercancel', up);
    };
    target.addEventListener('pointermove', move);
    target.addEventListener('pointerup', up);
    target.addEventListener('pointercancel', up);
  }
</script>

<svelte:window
  onkeydown={(e) => {
    if (e.key === 'Escape') {
      e.stopPropagation();
      onclose();
    }
  }}
/>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<section
  class="panel paper"
  class:dropping
  data-archive
  style:transform="translate({shift.x}px, {shift.y}px)"
  aria-label="Archive"
  onpointerdown={(e) => e.stopPropagation()}
>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <header title="Drag to move" onpointerdown={moveStart}>
    <h3>Archive</h3>
    <button type="button" class="ib" title="Open full screen" aria-label="Open the Archive full screen" onclick={() => openBoard('archive')}>
      <Icon name="expand" size={14} />
    </button>
    <button type="button" class="ib" aria-label="Close" onclick={onclose}><Icon name="x" size={14} /></button>
  </header>
  {#if cards === null}
    <p class="empty">Opening…</p>
  {:else if cards.length === 0}
    <p class="empty">Nothing here yet. Drag a card here (or onto the Archive button) to put it away.</p>
  {:else}
    <ul>
      {#each cards as c (c.kind + c.id)}
        {@const t = title(c)}
        <li>
          <span class="txt"><small>{t.kind}</small><b>{t.text}</b></span>
          <button type="button" class="btn" onclick={() => open(c)}>Open</button>
          <button type="button" class="btn" onclick={() => void back(c)}>Put back</button>
        </li>
      {/each}
    </ul>
  {/if}
  <p class="foot">Archived things still show in Find and count on the timesheet.</p>
</section>

<style>
  .panel {
    width: 320px;
    max-height: 100%;
    display: flex;
    flex-direction: column;
    gap: 8px;
    padding: 12px;
    border-radius: 12px;
    border-top: 4px solid var(--mut);
    box-shadow: var(--lift);
    overflow: auto;
    animation: slide calc(0.25s * var(--m)) var(--spring);
    /* Dragging over it mustn't select its text. */
    user-select: none;
    transition: box-shadow 0.15s;
  }

  .panel.dropping {
    box-shadow:
      0 0 0 3px var(--accent),
      var(--lift);
  }

  @keyframes slide {
    from {
      opacity: 0;
      transform: translateX(-14px);
    }
  }

  header {
    display: flex;
    align-items: center;
    gap: 4px;
    cursor: grab;
    touch-action: none;
  }

  header:active {
    cursor: grabbing;
  }

  h3 {
    flex: 1;
    margin: 0;
    font: 700 16px var(--display);
  }

  .ib {
    border: 0;
    background: none;
    color: var(--ink-2);
    width: 28px;
    height: 28px;
    border-radius: 7px;
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .ib:hover {
    background: color-mix(in srgb, var(--ink) 8%, transparent);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
    display: flex;
    flex-direction: column;
    gap: 2px;
  }

  li {
    display: flex;
    align-items: center;
    gap: 6px;
    padding: 6px 0;
    border-top: 1px solid var(--rule);
  }

  .txt {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
  }

  .txt small {
    font: 700 10px var(--ui);
    letter-spacing: 0.06em;
    text-transform: uppercase;
    color: var(--mut);
  }

  .txt b {
    font-size: 13px;
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  li .btn {
    padding: 3px 8px;
    font-size: 12px;
  }

  .empty,
  .foot {
    margin: 0;
    font-size: 12.5px;
    color: var(--mut);
  }

  .foot {
    font-size: 11.5px;
  }

  @media (prefers-reduced-motion: reduce) {
    .panel {
      animation: none;
    }
  }
</style>
