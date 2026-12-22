<script lang="ts">
  // "Clear old cards": archive many at once.
  import type { Desk } from '../lib/desk/desk.svelte';
  import { putAway } from '../lib/desk/drawers';

  let { desk }: { desk: Desk } = $props();
</script>

{#if desk.tidying}
  <div
    class="paper tidyup"
    role="dialog"
    aria-label="Clear old cards"
    tabindex="-1"
    onkeydown={(e) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        desk.tidying = false;
      }
    }}
  >
    <h3>Clear old cards</h3>
    <p class="sub">Archive entry cards and done tickets, off the Desk. Their hours and tickets are kept, in the Archive drawer.</p>
    <label class="opt" class:on={desk.tidyChoice === 'today'}>
      <input type="radio" name="tidy" value="today" bind:group={desk.tidyChoice} />
      <span>Everything from before today<small>{desk.beforeToday.length} {desk.beforeToday.length === 1 ? 'card' : 'cards'}</small></span>
    </label>
    <label class="opt" class:on={desk.tidyChoice === 'week'}>
      <input type="radio" name="tidy" value="week" bind:group={desk.tidyChoice} />
      <span>Everything older than this week<small>{desk.beforeWeek.length} {desk.beforeWeek.length === 1 ? 'card' : 'cards'}</small></span>
    </label>
    <label class="opt" class:on={desk.tidyChoice === 'picked'}>
      <input type="radio" name="tidy" value="picked" bind:group={desk.tidyChoice} />
      <span>Only the ones I pick<small>{desk.picked.length ? `${desk.picked.length} picked` : 'Pick cards with the Select tool first'}</small></span>
    </label>
    <p class="note">Notes, open tickets and pinned cards stay.</p>
    <div class="row">
      <button type="button" class="btn" onclick={() => (desk.tidying = false)}>Cancel</button>
      <button type="button" class="btn primary" disabled={!desk.tidyList.length} onclick={() => void putAway(desk, desk.tidyList)}>
        {desk.tidyList.length ? `Archive ${desk.tidyList.length}` : 'Nothing to archive'}
      </button>
    </div>
  </div>
{/if}

<style>
  .tidyup {
    position: absolute;
    left: 12px;
    bottom: 60px;
    z-index: 100000;
    width: min(400px, calc(100% - 24px));
    padding: 14px 16px;
  }

  .tidyup h3 {
    margin: 0 0 2px;
    font-size: 16px;
  }

  .tidyup .sub,
  .tidyup .note {
    margin: 0;
    font-size: 12.5px;
    color: var(--mut);
  }

  .tidyup .note {
    margin-top: 8px;
  }

  .tidyup .opt {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    margin-top: 8px;
    padding: 8px 10px;
    border: 1px solid var(--rule);
    border-radius: 9px;
    cursor: pointer;
  }

  .tidyup .opt.on {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }

  .tidyup .opt small {
    display: block;
    font-size: 12px;
    color: var(--mut);
  }

  .tidyup .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
    margin-top: 12px;
  }
</style>
