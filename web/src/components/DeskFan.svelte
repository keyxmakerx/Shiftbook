<script lang="ts">
  // The sheet behind a fanned-out pile (round 19), with its name and its buttons. The cards on
  // it are drawn by the Desk.
  import type { Desk } from '../lib/desk/desk.svelte';
  import { closeTickets } from '../lib/desk/cards';
  import Icon from './Icon.svelte';

  let { desk }: { desk: Desk } = $props();

  const fan = $derived(desk.fan);
</script>

{#if fan}
  <!-- The rest of the Desk dims while a pile is fanned out; a click on it puts the pile back. -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fan-dim"
    aria-hidden="true"
    onpointerdown={(e) => {
      if (e.button !== 0) return;
      e.stopPropagation();
      desk.fanned = null;
    }}
  ></div>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fan-sheet"
    class:done={fan.st.done}
    style:left="{fan.sheet.x}px"
    style:top="{fan.sheet.y}px"
    style:width="{fan.sheet.w}px"
    style:height="{fan.sheet.h}px"
    onpointerdown={(e) => e.stopPropagation()}
  >
    <div class="fan-head" role="toolbar" aria-label="Pile">
      <span class="fan-name">{fan.st.done ? 'Done today' : (fan.st.name ?? 'Pile')}</span>
      <span class="fan-count">{fan.members.length} {fan.members.length === 1 ? 'card' : 'cards'}</span>
      <span class="fan-gap"></span>
      {#if fan.open.length}
        <button type="button" class="btn" onclick={() => void closeTickets(desk, fan.open)}>
          <Icon name="check" size={13} />
          {fan.open.length === 1 ? 'Tick the ticket done' : `Tick all ${fan.open.length} tickets done`}
        </button>
      {/if}
      <button type="button" class="btn" title="Esc" onclick={() => (desk.fanned = null)}>Put back</button>
    </div>
  </div>
{/if}

<style>
  /* A fanned-out pile (round 19): the Desk dims behind it and its cards sit on a sheet. */
  .fan-dim {
    position: absolute;
    left: -50000px;
    top: -50000px;
    width: 100000px;
    height: 100000px;
    z-index: 49990;
    background: color-mix(in srgb, var(--bg, #000) 62%, transparent);
    animation: fan-fade calc(0.2s * var(--m)) ease-out both;
  }

  .fan-sheet {
    position: absolute;
    z-index: 49995;
    border-radius: 12px;
    background: color-mix(in srgb, var(--paper) 55%, var(--bg, #000));
    border: 1px solid color-mix(in srgb, var(--ink) 14%, transparent);
    box-shadow: var(--lift);
    animation: fan-grow calc(0.26s * var(--m)) var(--ease) both;
    transform-origin: 0 0;
  }

  .fan-sheet.done {
    border-color: color-mix(in srgb, var(--ok) 45%, transparent);
  }

  .fan-head {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 6px 12px 0 16px;
  }

  .fan-name {
    font: 700 15px var(--ui);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .fan-count {
    font: 600 12px var(--ui);
    color: var(--mut);
    white-space: nowrap;
  }

  .fan-gap {
    flex: 1;
  }

  .fan-head .btn {
    padding: 4px 10px;
    font-size: 12.5px;
    display: inline-flex;
    align-items: center;
    gap: 5px;
    white-space: nowrap;
  }

  @keyframes fan-fade {
    from {
      opacity: 0;
    }
  }

  @keyframes fan-grow {
    from {
      opacity: 0;
      transform: scale(0.96);
    }
  }

  @media (prefers-reduced-motion: reduce) {
    .fan-dim,
    .fan-sheet {
      animation: none;
    }
  }
</style>
