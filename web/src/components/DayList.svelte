<script lang="ts">
  // What the day holds, in one list: the work logged on it, then its tickets. The entries that
  // only add tickets up for the timesheet aren't shown beside the tickets they count.
  import { app, words } from '../lib/store.svelte';
  import { hasHome } from '../lib/words';
  import { longDay } from '../lib/format';
  import { phone } from '../lib/phone.svelte';
  import { refreshRepeating, repeating } from '../lib/repeating.svelte';
  import { openResponses } from '../lib/responses';
  import EntryRow from './EntryRow.svelte';
  import Icon from './Icon.svelte';
  import TicketLine from './TicketLine.svelte';

  const work = $derived(app.entries.filter((e) => !e.isTray));
  const tickets = $derived(app.tray?.items ?? []);

  // Tickets counted under a repeating thing show its name, so the list must be loaded.
  $effect(() => {
    if (repeating.items.length === 0 && tickets.some((i) => i.recurringId)) void refreshRepeating();
  });
</script>

<section class="paper card" aria-labelledby="day-list-h">
  <h3>
    <span id="day-list-h">{app.selected === app.today ? 'Today' : longDay(app.selected)}</span>
    {#if tickets.length}
      <button
        type="button"
        class="resp"
        title="Copy a saved response to paste into a ticket"
        onclick={(e) => void openResponses(e.currentTarget as HTMLElement)}
      >
        <Icon name="copy" size={13} /> Responses
      </button>
    {/if}
  </h3>
  {#if work.length}
    <div class="list" aria-label="Work">
      {#each work as entry, i (entry.id)}
        <EntryRow {entry} index={i} />
      {/each}
    </div>
  {/if}
  {#if tickets.length}
    <div class="tickets" class:after={work.length > 0} aria-label={words().tickets}>
      {#each tickets as item, i (item.id)}
        <TicketLine {item} index={work.length + i} />
      {/each}
    </div>
  {/if}
  {#if !work.length && !tickets.length}
    <p class="empty-note">
      {#if hasHome(app.prefs?.useMode)}
        Nothing down for this day yet. Type what you did in the box above and press Done.
      {:else}
        Nothing logged for this day yet. Type what you did, or paste a ticket, in the box above{phone.on ? '' : ' (N jumps to it)'}.
      {/if}
    </p>
  {/if}
</section>

<style>
  .card {
    /* The rows fit themselves to this, not to the window: it is narrow beside the Desk. */
    container-type: inline-size;
    padding: 12px 12px 10px;
  }

  h3 {
    margin: 0 4px 4px;
    min-height: 26px;
    display: flex;
    justify-content: space-between;
    align-items: center;
    font: 650 15px var(--display);
  }

  .resp {
    display: inline-flex;
    align-items: center;
    gap: 5px;
    height: 26px;
    padding: 0 8px;
    border: 0;
    border-radius: 7px;
    background: none;
    color: var(--mut);
    font: 600 12px var(--ui);
    cursor: pointer;
  }

  .resp:hover,
  .resp:focus-visible {
    color: var(--accent);
    background: color-mix(in srgb, var(--ink) 6%, transparent);
  }

  .after {
    margin-top: 4px;
    padding-top: 4px;
    border-top: 1px solid var(--rule);
  }

  .empty-note {
    margin: 4px;
  }
</style>
