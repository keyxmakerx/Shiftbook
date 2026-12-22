<script lang="ts">
  // The bar for the cards picked with Select: box them, tick them done, merge or line them up.
  import type { Desk } from '../lib/desk/desk.svelte';
  import { boxSelection } from '../lib/desk/boxes';
  import { closeTickets, lineUpSelected, mergePicked } from '../lib/desk/cards';
  import Icon from './Icon.svelte';

  let { desk }: { desk: Desk } = $props();
</script>

{#if desk.selected.size}
  <div class="selbar" role="toolbar" aria-label="Selection">
    <span>{desk.selected.size} selected · drag one to move them all</span>
    <button type="button" class="btn" onclick={() => boxSelection(desk)}><Icon name="box" size={13} /> Box these</button>
    {#if desk.pickedOpen.length}
      <button type="button" class="btn" onclick={() => void closeTickets(desk, desk.pickedOpen)}>
        <Icon name="check" size={13} />
        {desk.pickedOpen.length === 1 ? 'Tick the ticket done' : `Tick ${desk.pickedOpen.length} tickets done`}
      </button>
    {/if}
    {#if desk.pickedPair}
      {@const [keep, other] = desk.pickedPair}
      <button
        type="button"
        class="btn"
        title="“{other.description}” goes into “{keep.description}”: its time, notes and tickets"
        onclick={() => mergePicked(desk)}
      >
        <Icon name="list" size={13} /> Merge these two
      </button>
    {/if}
    {#if desk.selected.size > 1}
      <span class="lineup" role="group" aria-label="Line up">
        <span class="lbl">Line up</span>
        <button type="button" class="btn" onclick={() => void lineUpSelected(desk, 'row')}>In a row</button>
        <button type="button" class="btn" onclick={() => void lineUpSelected(desk, 'column')}>In a column</button>
        <button type="button" class="btn" onclick={() => void lineUpSelected(desk, 'grid')}>Tidy grid</button>
      </span>
    {/if}
    <button type="button" class="btn" onclick={() => (desk.selected = new Set())}>Clear</button>
  </div>
{/if}

<style>
  .lineup {
    display: inline-flex;
    align-items: center;
    gap: 6px;
    padding-left: 8px;
    border-left: 1px solid var(--rule);
  }

  .lineup .lbl {
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--mut);
  }

  .selbar {
    position: absolute;
    left: 50%;
    bottom: 56px;
    transform: translateX(-50%);
    display: flex;
    align-items: center;
    gap: 8px;
    padding: 6px 8px 6px 14px;
    border-radius: 11px;
    background: var(--paper);
    box-shadow: var(--lift);
    font-size: 13px;
    z-index: 5;
    white-space: nowrap;
  }

  .selbar .btn {
    padding: 4px 10px;
    font-size: 12.5px;
    display: inline-flex;
    gap: 5px;
    align-items: center;
  }
</style>
