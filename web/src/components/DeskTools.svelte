<script lang="ts">
  // Zoom and Fit, and one View menu for the rest (the daily-use review, 10 Nov).
  import type { Desk } from '../lib/desk/desk.svelte';
  import { viewMenu } from '../lib/desk/menus';
  import { toggleTimeline } from '../lib/desk/timeline';
  import { fit, zoomBy } from '../lib/desk/view';
  import Icon from './Icon.svelte';

  let { desk }: { desk: Desk } = $props();
</script>

<div class="tools" role="toolbar" aria-label="Desk view">
  <button type="button" aria-label="Zoom out" onclick={() => zoomBy(desk, 1 / 1.2)}><Icon name="minus" size={14} /></button>
  <button type="button" class="pct" title="Back to 100%" onclick={() => (desk.view = { ...desk.view, zoom: 1 })}>{Math.round(desk.view.zoom * 100)}%</button>
  <button type="button" aria-label="Zoom in" onclick={() => zoomBy(desk, 1.2)}><Icon name="plus" size={14} /></button>
  <button type="button" class="wide" title="Zoom to show the cards, down to 80% so they stay readable" onclick={() => fit(desk)}>Fit</button>
  <span class="sep"></span>
  {#if desk.mode === 'timeline'}
    <button type="button" class="wide" aria-pressed="true" onclick={() => void toggleTimeline(desk)}>
      <Icon name="calendar" size={14} />Back to my layout
    </button>
  {/if}
  <button type="button" class="wide" aria-haspopup="menu" onclick={(e) => viewMenu(desk, e)}>View<Icon name="down" size={13} /></button>
</div>

<style>
  .tools .sep {
    width: 1px;
    margin: 4px 3px;
    background: var(--rule);
  }

  .tools button[aria-pressed='true'] {
    background: color-mix(in srgb, var(--accent) 14%, transparent);
    color: var(--accent);
  }

  .tools .wide {
    gap: 5px;
    grid-auto-flow: column;
  }

  .tools {
    position: absolute;
    left: 12px;
    bottom: 12px;
    display: flex;
    gap: 2px;
    padding: 3px;
    border-radius: 9px;
    background: var(--glass);
    box-shadow: var(--shadow);
    backdrop-filter: blur(6px);
  }

  .tools button {
    border: 0;
    background: none;
    color: var(--ink-2);
    min-width: 30px;
    height: 28px;
    border-radius: 6px;
    display: grid;
    place-items: center;
    cursor: pointer;
    font: 600 12px var(--ui);
  }

  .tools button:hover {
    background: color-mix(in srgb, var(--ink) 8%, transparent);
    color: var(--ink);
  }

  .tools .pct {
    font-family: var(--mono);
    min-width: 46px;
  }

  .tools .wide {
    padding: 0 10px;
  }
</style>
