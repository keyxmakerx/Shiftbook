<script lang="ts">
  // "Needs you" (round 23): the things waiting that aren't on the day yet, in one card. Repeating
  // things that are late or due now come first (crates/core decides which: `on_desk_today`), then
  // the tickets still open from before: the first few, with the rest behind Show. Ones that
  // come back on a later day wait under a fold.
  import type { CarriedItem } from '../lib/api';
  import { ageOf, ageWords } from '../lib/age';
  import { clearFollowUp, comeBackWords } from '../lib/bringUp';
  import { deskPanel } from '../lib/deskPanel.svelte';
  import { dayMonth, weekdayShort } from '../lib/format';
  import { paperMenu } from '../lib/menu.svelte';
  import { closePanel, openNotepad, panel, panelOpenAt, togglePanel } from '../lib/panel.svelte';
  import { markDone, openRepeating, refreshRepeating, repeating, startWork } from '../lib/repeating.svelte';
  import { app } from '../lib/store.svelte';
  import { carriedMenu, carryCarried, setCarriedDone } from '../lib/trayActions';
  import Icon from './Icon.svelte';
  import ItemPanel from './ItemPanel.svelte';
  import TicketChip from './TicketChip.svelte';

  /** How many still-open tickets show before "Show". */
  const FIRST = 3;

  // On the first showing, and again when a new day makes new things due.
  $effect(() => {
    void app.today;
    void refreshRepeating();
  });

  const due = $derived(app.selected === app.today ? repeating.items.filter((r) => r.onDesk) : []);
  const awake = $derived(app.tray?.carried.filter((c) => !c.snoozedUntil) ?? []);
  const asleep = $derived(app.tray?.carried.filter((c) => c.snoozedUntil) ?? []);
  // One more than the first few isn't worth a button.
  const shown = $derived(deskPanel.allOpen || awake.length <= FIRST + 1 ? awake : awake.slice(0, FIRST));
  const folded = $derived(awake.length > FIRST + 1);

  const keyOf = (item: CarriedItem) => `tray:${item.id}`;
  const isOpen = (item: CarriedItem) => !item.entryId && panelOpenAt(keyOf(item), 'row');
  const menuFor = (item: CarriedItem) => carriedMenu(item, () => openNotepad(keyOf(item), 'row'));
  /** The first line of the ticket's notepad, or the entry it is on. */
  const about = (item: CarriedItem) => item.note?.split('\n')[0] ?? (item.entryTitle ? `on ${item.entryTitle}` : '');
</script>

{#if due.length || awake.length || asleep.length}
  <section class="paper card" aria-labelledby="needs-h">
    <h3 id="needs-h">Needs you</h3>
    <ul>
      {#each due as r (r.id)}
        <li>
          <Icon name="repeat" size={16} />
          <span class="what">
            <b title={r.name}>{r.name}</b>
            <small class:late={r.state === 'overdue'}>{r.state === 'renewed' ? 'put in the new expiry date' : `due ${r.dueWords}`}</small>
          </span>
          <span class="acts">
            {#if r.state === 'renewed'}
              <button type="button" class="btn" onclick={() => openRepeating(r.id, true)}>New date…</button>
            {:else if r.expires}
              <button type="button" class="btn rep" onclick={() => startWork(r)}>Start renewal</button>
              <button type="button" class="btn" onclick={() => openRepeating(r.id, true)}>Renewed…</button>
            {:else}
              <button type="button" class="btn primary" onclick={() => void markDone(r.id, r.name)}>✓ Done</button>
            {/if}
            <button type="button" class="ib" aria-label="Open {r.name}" title="Open" onclick={() => openRepeating(r.id)}>
              <Icon name="open" size={14} />
            </button>
          </span>
        </li>
      {/each}
      {#each shown as item (item.id)}
        {@const age = ageOf(app.ages, item.ticket)}
        <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_noninteractive_element_interactions -->
        <li
          class:opened={isOpen(item)}
          class:pad={!item.entryId}
          use:paperMenu={() => menuFor(item)}
          tabindex="-1"
          onclick={(e) => {
            // A ticket on an entry has no notepad or options of its own to slide out.
            if (!item.entryId && !(e.target as HTMLElement).closest('button, a')) togglePanel(keyOf(item), false, 'row');
          }}
        >
          <button
            type="button"
            class="tick"
            title="Still open. Click when it is done."
            aria-label="{item.ticket} is still open; mark it done"
            aria-pressed="false"
            onclick={() => void setCarriedDone(item, true)}
          ></button>
          <span class="what">
            <TicketChip number={item.ticket} links={item.links} color="var(--warn)" />
            <small>
              <span
                class="age"
                class:stale={age?.stale}
                title="Last worked on {weekdayShort(item.date)} {dayMonth(item.date)}{age ? ` · open since ${weekdayShort(age.since)} ${dayMonth(age.since)}` : ''}"
                >{ageWords(age) || `from ${weekdayShort(item.date)} ${dayMonth(item.date)}`}</span
              >
              {#if about(item)}<span class="note" title={item.note ?? item.entryTitle ?? ''}>{about(item)}</span>{/if}
            </small>
          </span>
          <button type="button" class="today" title="Working on it again: put it on this day with 15 minutes" onclick={() => void carryCarried(item)}>
            <Icon name="plus" size={12} /> {app.selected === app.today ? 'Today' : 'This day'}
          </button>
        </li>
        {#if isOpen(item)}
          <li class="under">
            <ItemPanel tray={item} menu={() => menuFor(item)} focusPad={panel.focusPad} onclose={closePanel} />
          </li>
        {/if}
      {/each}
    </ul>
    {#if folded}
      <button type="button" class="fold" aria-expanded={deskPanel.allOpen} onclick={() => (deskPanel.allOpen = !deskPanel.allOpen)}>
        {#if deskPanel.allOpen}
          Show only the first {FIRST}
        {:else}
          {awake.length - FIRST} more still open <b>Show</b>
        {/if}
      </button>
    {/if}
    {#if asleep.length}
      <button type="button" class="fold" aria-expanded={deskPanel.waiting} onclick={() => (deskPanel.waiting = !deskPanel.waiting)}>
        {asleep.length} coming back later <b>{deskPanel.waiting ? 'Hide' : 'Show'}</b>
      </button>
      {#if deskPanel.waiting}
        <ul>
          {#each asleep as item (item.id)}
            <li class="zz" use:paperMenu={() => menuFor(item)}>
              <Icon name="clock" size={14} />
              <span class="what">
                <TicketChip number={item.ticket} links={item.links} color="var(--mut)" />
                <small title="It still counts as open">
                  <span>{comeBackWords(item.snoozedUntil ?? app.today, app.today)}</span>
                  {#if about(item)}<span class="note">{about(item)}</span>{/if}
                </small>
              </span>
              <button type="button" class="today" title="Put it back with your open tickets now" onclick={() => void clearFollowUp('ticket', item.ticket, item.ticket)}>Bring back</button>
            </li>
          {/each}
        </ul>
      {/if}
    {/if}
  </section>
{/if}

<style>
  .card {
    padding: 12px 16px 10px;
    border-top: 3px solid var(--warn);
  }

  h3 {
    margin: 0 0 4px;
    font: 650 15px var(--display);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 6px 8px;
    padding: 6px 0;
    border-top: 1px solid var(--rule);
    outline-offset: -2px;
  }

  li:first-child {
    border-top: 0;
  }

  li.pad {
    cursor: pointer;
  }

  li.under {
    display: block;
    border-top: 0;
    padding: 0 0 6px;
  }

  .zz {
    opacity: 0.8;
  }

  /* The name keeps room to be read: when the buttons leave it less than about 9em they drop to
     the next line (round 21: "Wildcard cert renewal" was cut to "W…"). */
  .what {
    flex: 1 1 9em;
    min-width: min(9em, 100%);
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
  }

  .what b {
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    display: flex;
    gap: 8px;
    max-width: 100%;
    font-size: 12px;
    color: var(--mut);
    white-space: nowrap;
  }

  small.late {
    color: var(--bad);
    font-weight: 600;
  }

  .note {
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .age.stale {
    color: var(--warn);
    font-weight: 700;
  }

  .acts {
    display: inline-flex;
    align-items: center;
    gap: 6px;
  }

  .btn.rep {
    color: var(--rep);
    border-color: color-mix(in srgb, var(--rep) 45%, transparent);
  }

  .ib {
    border: 0;
    background: none;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    color: var(--mut);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .tick {
    flex: none;
    width: 18px;
    height: 18px;
    padding: 0;
    border-radius: 50%;
    border: 2px dashed var(--warn);
    background: none;
    cursor: pointer;
  }

  .tick:hover {
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ok) 20%, transparent);
  }

  .today {
    display: inline-flex;
    align-items: center;
    gap: 4px;
    padding: 3px 8px;
    border: 1px solid var(--rule);
    border-radius: 7px;
    background: var(--paper);
    color: var(--ink);
    font: 600 12px var(--ui);
    cursor: pointer;
  }

  .today:hover {
    border-color: color-mix(in srgb, var(--accent) 45%, transparent);
  }

  .fold {
    width: 100%;
    display: flex;
    justify-content: space-between;
    padding: 7px 0;
    border: 0;
    border-top: 1px solid var(--rule);
    background: none;
    color: var(--ink-2);
    font: 500 13px var(--ui);
    text-align: left;
    cursor: pointer;
  }

  .fold b {
    color: var(--accent);
  }
</style>
