<script lang="ts">
  import { ageOf, ageWords } from '../lib/age';
  // One card on the Desk (the Canvas): an entry, a ticket, a note or an Inbox scrap.
  // Drag to move it (saved when you let go); click an entry or a ticket for its notepad and
  // options underneath (round 12); double-click to open it; right-click for its paper menu.
  // The card is the record itself: changes show everywhere else too.
  import { api } from '../lib/api';
  import type { CanvasCard } from '../lib/api';
  import { followUpItem } from '../lib/bringUp';
  import { entryMenu } from '../lib/entryActions';
  import { dayMonth, fmtMinutes, relativeDay, weekdayShort } from '../lib/format';
  import { paperMenu, type MenuItem, type MenuSpec } from '../lib/menu.svelte';
  import { KIND_LABEL, snippet } from '../lib/notes';
  import { closePanel, openNotepad, panel, panelOpenAt } from '../lib/panel.svelte';
  import { app, attempt, focusLog, openNote, openWiki, projectById, projectColor, refreshInbox } from '../lib/store.svelte';
  import { toast } from '../lib/toast.svelte';
  import { logNoteItem, moveToWikiItem, noteKindItem } from '../lib/noteActions';
  import { pinMenuItem } from '../lib/pins.svelte';
  import { trayMenu } from '../lib/trayActions';
  import { openWindow } from '../lib/windows.svelte';
  import Icon from './Icon.svelte';
  import ItemPanel from './ItemPanel.svelte';
  import TicketGroup from './TicketGroup.svelte';
  import MopChip from './MopChip.svelte';
  import { openMopWindow } from '../lib/mops.svelte';
  import RenameBox from './RenameBox.svelte';
  import TicketNumber from './TicketNumber.svelte';
  import { renaming, startRename } from '../lib/rename.svelte';
  import { workTickets } from '../lib/workTickets';
  import { moreLines } from '../lib/putOnTicket';
  import { dragButton } from '../lib/rightDrag';

  let {
    card,
    x = card.x,
    y = card.y,
    zoom,
    locked = false,
    linking = false,
    selected = false,
    dropping = false,
    faded = false,
    extra,
    ondrag,
    lineUp,
    onmove,
    onchanged,
    onlink,
    onattach,
    onpick,
    onopen,
    onheight,
    z,
    enter,
  }: {
    card: CanvasCard;
    zoom: number;
    /** Dropped at a new spot, in canvas units, with the pointer's screen point. */
    onmove: (x: number, y: number, at: { cx: number; cy: number }) => void;
    /** Something about the record changed; reload the Desk. */
    onchanged: () => void;
    /** Shown where (the timeline puts cards elsewhere); defaults to the card's own spot. */
    x?: number;
    y?: number;
    /** Can't be dragged (the timeline). */
    locked?: boolean;
    /** Picking the other end of a new link: a click picks this card. */
    linking?: boolean;
    /** Part of the selection (they move together). */
    selected?: boolean;
    /** "Just today" is on and this card isn't from today: it fades back. */
    faded?: boolean;
    /** Something is being dragged onto it (it would make a pile). */
    dropping?: boolean;
    /** More menu rows from the Desk (filing in a drawer, archiving). */
    extra?: () => MenuItem[];
    /** Being dragged this far (canvas units), with the pointer's screen point. */
    ondrag?: (dx: number, dy: number, at: { cx: number; cy: number }) => void;
    /** Where a drag to (x, y) lands, given whether Shift is held to line it up (round 15). */
    lineUp?: (x: number, y: number, on: boolean) => { x: number; y: number };
    /** "Link to another card" was chosen on this card. */
    onlink?: () => void;
    /** "Add to an entry" was chosen on this ticket card: the next card picked gets it. */
    onattach?: () => void;
    /** This card was picked as the other end of a link. */
    onpick?: () => void;
    /** Opening it (double-click or Enter) does this instead (a board opens notes in its Notebook). */
    onopen?: () => void;
    /** Its height as laid out (canvas units), so the Desk's lines meet its edge. */
    onheight?: (h: number) => void;
    /** Stacked at this height instead of its own (a fanned-out pile's cards sit above the Desk). */
    z?: number;
    /** It comes out of a pile: slides in from this far away (canvas units), the `i`th card. */
    enter?: { dx: number; dy: number; i: number };
  } = $props();

  let el: HTMLElement | undefined = $state();
  /** The entry's tickets are open in their floating box (round 14). */
  let group = $state(false);
  let drag = $state<{ dx: number; dy: number } | null>(null);
  let height = $state(0);
  $effect(() => {
    if (height > 0) onheight?.(height);
  });

  const key = $derived(`${card.kind}:${card.id}`);
  // 'card': the same ticket's row in the Tickets tray beside the Desk has this key too.
  const open = $derived(panelOpenAt(key, 'card'));
  // Entries and tickets have the slide-out; notes open in Notes, scraps get logged.
  const hasPanel = $derived(!!card.entry || !!card.tray);
  let openedAt = 0;

  /** A click opens the slide-out; a later click folds it (a double-click's second click doesn't). */
  function clicked() {
    if (!hasPanel) return;
    if (!open) {
      panel.focusPad = false;
      panel.from = 'card';
      panel.open = key;
      openedAt = Date.now();
    } else if (Date.now() - openedAt > 400) {
      closePanel();
    }
  }

  const NOTE_COLOR: Record<string, string> = {
    jot: '#de9930',
    daily: '#6b7682',
    meeting: '#c98a22',
    page: '#8c4f7a',
    mop: '#178f7c',
  };

  const color = $derived(
    card.entry
      ? projectColor(card.entry.projectId)
      : card.tray
        ? card.tray.item.projectId
          ? projectColor(card.tray.item.projectId)
          : 'var(--accent)'
        : card.note
          ? card.note.projectId
            ? projectColor(card.note.projectId)
            : (NOTE_COLOR[card.note.kind] ?? 'var(--none)')
          : 'var(--bad)',
  );

  const dayWord = (iso: string) => (iso === app.today ? '' : ` · ${relativeDay(iso, app.today)}`);

  // ----- moving -----
  function down(e: PointerEvent) {
    if (!dragButton(e)) return;
    // A right-click that doesn't move is for the menu: it never opens or picks the card.
    const left = e.button === 0;
    if (linking) {
      if (!left) return;
      e.stopPropagation();
      onpick?.();
      return;
    }
    // A button on the card (the tickets strip) gets its own click; the Desk mustn't take the
    // pointer for panning.
    if ((e.target as HTMLElement).closest('input, textarea, button')) {
      e.stopPropagation();
      return;
    }
    // No text selection or browser drag from a card: either one takes the pointer away and the
    // card sticks. Focus by hand, since this stops the press from focusing it.
    e.preventDefault();
    window.getSelection()?.removeAllRanges();
    el?.focus({ preventScroll: true });
    if (locked) {
      if (left) clicked();
      return;
    }
    e.stopPropagation();
    const start = { x: e.clientX, y: e.clientY };
    let moved = false;
    let last = start;
    el?.setPointerCapture(e.pointerId);
    const follow = (shift: boolean) => {
      const to = { x: x + (last.x - start.x) / zoom, y: y + (last.y - start.y) / zoom };
      const at = lineUp ? lineUp(to.x, to.y, shift) : to;
      drag = { dx: at.x - x, dy: at.y - y };
      ondrag?.(drag.dx, drag.dy, { cx: last.x, cy: last.y });
    };
    const move = (m: PointerEvent) => {
      if (!moved && Math.hypot(m.clientX - start.x, m.clientY - start.y) < 4) return;
      moved = true;
      last = { x: m.clientX, y: m.clientY };
      follow(m.shiftKey);
    };
    // Pressing or letting go of Shift mid-drag lines up (or lets go) without moving the mouse.
    const shiftKey = (k: KeyboardEvent) => {
      if (k.key === 'Shift' && moved) follow(k.type === 'keydown');
    };
    const up = (u: PointerEvent) => {
      el?.removeEventListener('pointermove', move);
      el?.removeEventListener('pointerup', up);
      el?.removeEventListener('pointercancel', up);
      window.removeEventListener('keydown', shiftKey);
      window.removeEventListener('keyup', shiftKey);
      if (moved && drag) onmove(Math.round(x + drag.dx), Math.round(y + drag.dy), { cx: u.clientX, cy: u.clientY });
      else if (left) clicked();
      drag = null;
    };
    el?.addEventListener('pointermove', move);
    el?.addEventListener('pointerup', up);
    el?.addEventListener('pointercancel', up);
    window.addEventListener('keydown', shiftKey);
    window.addEventListener('keyup', shiftKey);
  }

  // ----- opening -----
  async function logScrap() {
    if (!card.inbox) return;
    const scrap = card.inbox;
    if (await attempt(() => api.setInboxDeleted(scrap.id, true).then(() => true))) {
      await attempt(refreshInbox);
      // The entry it becomes shows where the scrap was.
      focusLog(scrap.text, { x: card.x, y: card.y });
    }
  }

  function openCard() {
    if (onopen) onopen();
    else if (card.entry) {
      closePanel();
      app.drawer = card.entry.id;
    } else if (card.note) {
      // Wiki pages and templates open in the wiki, a MOP in its own window (round 18).
      const n = card.note;
      if (n.kind === 'page' || (n.kind === 'mop' && n.template)) openWiki(n.id);
      else if (n.kind === 'mop') openMopWindow(n.id);
      else openNote(n.id);
    }
    else if (card.inbox) void logScrap();
    else if (card.tray) {
      // A ticket has no details screen: its notepad opens in a window that can be moved about
      // (round 19; it used to fill the screen). Full screen is one button away on the window.
      closePanel();
      openWindow('tray', card.tray.item.id);
    }
  }

  // ----- menus -----
  /** The card's own menu, with the Desk's rows for it (link, file, archive) above its last
   *  row (Delete, Archive or Remove). */
  function menu(): MenuSpec | null {
    const own = cardMenu();
    if (!own) return null;
    const desk: MenuItem[] = [
      ...(onattach ? [{ label: 'Add to an entry', icon: 'ticket' as const, act: () => onattach?.() }] : []),
      ...(onlink ? [{ label: 'Link to another card', icon: 'link' as const, act: () => onlink?.() }] : []),
      ...(extra?.() ?? []),
    ];
    if (desk.length) own.sections.splice(Math.max(1, own.sections.length - 1), 0, { items: desk });
    return own;
  }

  function archiveNote(note: NonNullable<CanvasCard['note']>) {
    void attempt(() => api.setNoteArchived(note.id, true).then(() => true)).then((ok) => {
      if (!ok) return;
      onchanged();
      toast(`Archived “${note.title}”`, 'Undo', () => {
        void attempt(() => api.setNoteArchived(note.id, false)).then(onchanged);
      }, () => void attempt(() => api.setNoteArchived(note.id, true)).then(onchanged));
    });
  }

  function cardMenu(): MenuSpec | null {
    if (card.entry) return entryMenu(card.entry, 'card', card.work);
    if (card.tray) return trayMenu(card.tray.item, () => openNotepad(key, 'card'));
    if (card.note) {
      // About a dozen rows (the daily-use review, 10 Nov): times, days and kinds open in place,
      // the rarer things are under More.
      const note = card.note;
      const items: MenuItem[] = [
        note.kind === 'page' || (note.kind === 'mop' && note.template)
          ? { label: 'Open in the wiki', icon: 'book', act: () => openWiki(note.id) }
          : note.kind === 'mop'
            ? { label: 'Open the MOP', icon: 'book', act: () => openMopWindow(note.id) }
            : { label: 'Open in Notes', icon: 'open', act: () => openNote(note.id) },
      ];
      // A card the owner put somewhere passes its spot on in storage; one placed
      // automatically passes on where it shows now.
      if (note.kind === 'jot') items.push(logNoteItem(note, onchanged, card.placed ? undefined : { x: card.x, y: card.y }));
      items.push(followUpItem('note', note.id, note.title));
      const kind = noteKindItem(note, onchanged);
      if (kind) items.push(kind);
      const wiki = moveToWikiItem(note, onchanged);
      items.push({
        label: 'More',
        icon: 'more',
        sub: [
          {
            items: [
              { label: 'Open in a window', icon: 'expand', act: () => openWindow('note', note.id) },
              pinMenuItem('note', note.id),
              ...(wiki ? [wiki] : []),
            ],
          },
        ],
      });
      return {
        sections: [
          { head: note.title, items },
          { items: [{ label: 'Archive', icon: 'archive', act: () => archiveNote(note) }] },
        ],
      };
    }
    if (card.inbox) {
      const scrap = card.inbox;
      return {
        sections: [
          { head: 'Inbox scrap', items: [{ label: 'Log it', icon: 'log', act: () => void logScrap() }] },
          {
            items: [
              {
                label: 'Remove',
                icon: 'trash',
                danger: true,
                act: () =>
                  void attempt(() => api.setInboxDeleted(scrap.id, true).then(() => true)).then((ok) => {
                    if (!ok) return;
                    void attempt(refreshInbox);
                    toast('Removed from the Inbox', 'Undo', () => {
                      void attempt(() => api.setInboxDeleted(scrap.id, false)).then(() => attempt(refreshInbox));
                    }, () => void attempt(() => api.setInboxDeleted(scrap.id, true)).then(() => attempt(refreshInbox)));
                  }),
              },
            ],
          },
        ],
      };
    }
    return null;
  }
</script>

{#snippet todoCount(n: number)}
  {#if n > 0}{' · '}<span class="todo" title="{n} {n === 1 ? 'to-do' : 'to-dos'} not ticked yet">☐ {n}</span>{/if}
{/snippet}

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  data-card={key}
  class="card paper"
  class:scrap={!!card.inbox}
  class:lifted={!!drag}
  class:locked
  class:picking={linking}
  class:selected
  class:dropping
  class:faded
  class:opened={open}
  bind:this={el}
  bind:offsetHeight={height}
  style:--c={color}
  style:left="{x + (drag?.dx ?? 0)}px"
  style:top="{y + (drag?.dy ?? 0)}px"
  style:z-index={drag ? 99999 : open ? 99998 : (z ?? card.z)}
  class:fan-in={!!enter}
  style:--fx={enter ? `${enter.dx}px` : null}
  style:--fy={enter ? `${enter.dy}px` : null}
  style:--fi={enter?.i ?? null}
  role="button"
  tabindex="0"
  aria-expanded={hasPanel ? open : undefined}
  title={hasPanel
    ? 'Drag to move · click for the notepad and options · double-click to open · right-click for everything'
    : 'Drag to move · double-click to open · right-click for options'}
  onpointerdown={down}
  ondblclick={(e) => {
    e.stopPropagation();
    openCard();
  }}
  onkeydown={(e) => {
    if (e.target !== el) return;
    if (e.key === 'Enter') openCard();
    else if (e.key === 'F2' && card.entry) {
      e.preventDefault();
      startRename(card.entry.id, 'card');
    } else if (e.key === ' ' && hasPanel) {
      e.preventDefault();
      clicked();
    }
  }}
  use:paperMenu={menu}
>
  {#if card.entry}
    {@const e = card.entry}
    <span class="kind">
      {#if card.work.length}
        {@const days = new Set([e.date, ...card.work.map((w) => w.date)]).size}
        Entry · {fmtMinutes(card.workMinutes ?? e.minutes)} · {days > 1 ? `${days} days` : `${card.work.length + 1} entries`}
      {:else}Entry · {fmtMinutes(e.minutes)}{dayWord(e.date)}{/if}
      {@render todoCount(e.todos + card.work.reduce((n, w) => n + w.todos, 0))}
    </span>
    {#if renaming.id === e.id && renaming.from === 'card'}
      <RenameBox entry={e} also={card.work} />
    {:else}
      <span class="named">
        <span class="title">{e.description || 'Untitled'}</span>
        {#if !locked}
          <button
            type="button"
            class="pen"
            title="Rename (F2)"
            aria-label="Rename"
            onclick={(ev) => { ev.stopPropagation(); startRename(e.id, 'card'); }}
          >✎</button>
        {/if}
      </span>
    {/if}
    <span class="sub">{projectById(e.projectId)?.name ?? 'No project'}</span>
    {@const all = workTickets(card)}
    {#if all.length}
      {@const still = all.filter((t) => !t.done).length}
      <button
        type="button"
        class="tstrip"
        class:still={still > 0}
        aria-expanded={group}
        title="{all.map((t) => t.number).join(', ')} · click to open them"
        onclick={(ev) => {
          ev.stopPropagation();
          closePanel();
          group = !group;
        }}
      >
        <Icon name="ticket" size={12} />
        <span class="tn">{all.length === 1 ? all[0]!.number : `${all.length} tickets`}</span>
        {#if still}<span class="so">{still} open</span>{/if}
      </button>
    {/if}
    {#if e.notes}<span class="padline">✎ {e.notes.split('\n')[0]}</span>{/if}
  {:else if card.tray}
    {@const t = card.tray}
    <span class="kind">
      {#if t.item.done}Ticket{:else}
        {@const age = ageOf(app.ages, t.item.ticket)}
        <span class="open" class:stale={age?.stale} title={age && age.days > 0 ? `Open since ${weekdayShort(age.since)} ${dayMonth(age.since)}` : null}>{ageWords(age) || 'Still open'}</span>
      {/if} · {fmtMinutes(t.item.minutes)}{dayWord(t.date)}
      {@render todoCount(t.item.todos)}
    </span>
    <span class="title mono"><TicketNumber number={t.item.ticket} /></span>
    <!-- A ticket's MOP shows here; "+ MOP" stays off the card's front (round 19): it's in the
         slide-out, the right-click menu and Ctrl+Space. -->
    <MopChip ticket={t.item.ticket} />
    {@const more = moreLines(t.item.note)}
    <span class="sub" class:one={more > 0} class:muted={!t.item.note}>
      {t.item.note?.split('\n')[0] ?? (t.item.projectId ? projectById(t.item.projectId)?.name : 'Click for its notepad')}
    </span>
    {#if more > 0}<span class="more">✎ {more} more {more === 1 ? 'line' : 'lines'} in its notepad</span>{/if}
  {:else if card.note}
    {@const n = card.note}
    <span class="kind">{KIND_LABEL[n.kind]} note{@render todoCount(n.todos)}</span>
    <span class="title">{n.title}</span>
    {#if snippet(n.body, n.title, '', 90)}<span class="sub">{snippet(n.body, n.title, '', 90)}</span>{/if}
  {:else if card.inbox}
    <span class="kind">Inbox scrap</span>
    <span class="title">{card.inbox.text}</span>
  {/if}
</div>
{#if group && card.entry}
  <div class="tgroup" style:left="{x + 230}px" style:top="{y}px">
    <TicketGroup {card} {onchanged} onclose={() => (group = false)} />
  </div>
{/if}
{#if open && (card.entry || card.tray)}
  <div class="under" style:left="{x}px" style:top="{y + height}px">
    <ItemPanel
      entry={card.entry}
      also={card.work}
      tray={card.tray?.item}
      menu={() => menu() ?? { sections: [] }}
      focusPad={panel.focusPad}
      onclose={closePanel}
      onsaved={onchanged}
    />
  </div>
{/if}

<style>
  .card.faded:not(:hover, :focus-within, .lifted, .selected) {
    opacity: 0.3;
    filter: saturate(0.4);
  }

  .card {
    position: absolute;
    width: 220px;
    max-height: 120px;
    overflow: hidden;
    padding: 8px 11px 10px;
    border-top: 3px solid var(--c);
    border-radius: 5px;
    display: flex;
    flex-direction: column;
    gap: 2px;
    cursor: grab;
    user-select: none;
    touch-action: none;
    /* Cards glide to and from the timeline. */
    transition:
      box-shadow 0.2s,
      transform 0.25s var(--spring),
      left calc(0.55s * var(--m)) var(--ease),
      top calc(0.55s * var(--m)) var(--ease);
  }

  .card:hover {
    box-shadow: var(--lift);
  }

  /* Out of a pile being fanned: each card slides from the pile to its spot, one after another. */
  .card.fan-in {
    animation: fan-in calc(0.32s * var(--m)) var(--ease) backwards;
    animation-delay: calc(min(var(--fi, 0), 12) * 22ms * var(--m));
  }

  @keyframes fan-in {
    from {
      opacity: 0;
      transform: translate(var(--fx, 0), var(--fy, 0)) scale(0.9);
    }
  }

  .card:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 2px;
  }

  .card.locked {
    cursor: default;
  }

  .card.picking {
    cursor: crosshair;
    box-shadow:
      0 0 0 2px color-mix(in srgb, var(--accent) 55%, transparent),
      var(--shadow);
  }

  .card.lifted {
    cursor: grabbing;
    transform: scale(1.03) rotate(0.4deg);
    box-shadow: var(--lift);
    transition: none;
  }

  .card.scrap {
    outline: 1.5px dashed var(--bad);
    outline-offset: -1.5px;
  }

  .kind {
    font-size: 10px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    font-weight: 700;
    color: var(--mut);
  }

  .todo {
    color: var(--ink);
    white-space: nowrap;
  }

  .named {
    display: flex;
    align-items: flex-start;
    gap: 6px;
  }

  .pen {
    flex: none;
    margin-left: auto;
    border: 1px solid var(--rule);
    background: var(--paper);
    border-radius: 6px;
    padding: 0 6px;
    font-size: 12px;
    line-height: 1.5;
    color: var(--mut);
    cursor: pointer;
    opacity: 0;
  }

  .card:hover .pen,
  .card:focus-visible .pen,
  .pen:focus-visible {
    opacity: 1;
  }

  .pen:hover {
    color: var(--accent);
    border-color: var(--accent);
  }

  @media (hover: none) {
    .pen {
      display: none;
    }
  }

  .title {
    font-weight: 600;
    font-size: 13.5px;
    line-height: 1.3;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .mono {
    font-family: var(--mono);
    font-size: 13px;
  }

  .sub {
    font-size: 12px;
    color: var(--ink-2);
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 2;
    line-clamp: 2;
    -webkit-box-orient: vertical;
  }

  .sub.muted {
    color: var(--mut);
    font-style: italic;
  }

  /* A ticket whose notepad says more: its first line on one line, then how much more. */
  .sub.one {
    -webkit-line-clamp: 1;
    line-clamp: 1;
  }

  .more {
    font-size: 11.5px;
    color: var(--mut);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .card.dropping {
    box-shadow:
      0 0 0 3px var(--accent),
      var(--lift);
    transform: scale(1.02);
  }

  .card.selected {
    box-shadow:
      0 0 0 2px color-mix(in srgb, var(--accent) 70%, transparent),
      var(--shadow);
  }

  .card.opened {
    box-shadow:
      0 0 0 2px var(--accent),
      var(--lift);
    border-radius: 5px 5px 0 0;
  }

  .under {
    position: absolute;
    width: 300px;
    z-index: 99997;
  }

  .tgroup {
    position: absolute;
    z-index: 99997;
  }

  .tstrip {
    align-self: flex-start;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    max-width: 100%;
    margin-top: 2px;
    padding: 2px 8px 2px 6px;
    border: 1px solid var(--rule);
    border-radius: 10px;
    background: color-mix(in srgb, var(--ink) 4%, transparent);
    font: 600 11px var(--mono);
    color: var(--ink-2);
    cursor: pointer;
  }

  .tstrip:hover,
  .tstrip[aria-expanded='true'] {
    border-color: var(--accent);
  }

  .tn {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .so {
    font: 700 10px var(--ui);
    color: var(--warn);
    text-transform: uppercase;
    letter-spacing: 0.04em;
  }

  .padline {
    font-size: 11.5px;
    color: var(--mut);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .open {
    color: var(--warn);
  }

  /* Open long enough to stand out (Settings → Your day sets the days). */
  .open.stale {
    padding: 1px 5px;
    border-radius: 3px;
    color: var(--paper);
    background: var(--warn);
  }

  @media (prefers-reduced-motion: reduce) {
    .card,
    .card.lifted {
      transition: none;
      transform: none;
    }

    .card.fan-in {
      animation: none;
    }
  }
</style>
