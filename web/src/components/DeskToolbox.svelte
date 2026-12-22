<script lang="ts">
  // The toolbox: the hand, Select, Box, and "Go to" one of your boxes.
  import type { Desk } from '../lib/desk/desk.svelte';
  import { boxName, fit, goToBox } from '../lib/desk/view';
  import { projectColor } from '../lib/store.svelte';
  import Icon from './Icon.svelte';

  let { desk }: { desk: Desk } = $props();
</script>

<div class="toolbox" class:shut={!desk.toolbox} role="toolbar" aria-label="Desk tools" aria-orientation="vertical">
  <button type="button" class="tb fold" title={desk.toolbox ? 'Fold the toolbox away' : 'Open the toolbox'} aria-expanded={desk.toolbox} onclick={() => (desk.toolbox = !desk.toolbox)}>
    <Icon name={desk.toolbox ? 'left' : 'right'} size={13} />
  </button>
  {#if desk.toolbox}
    <button type="button" class="tb" aria-pressed={desk.tool === 'hand'} title="Move around: drag empty paper to pan" onclick={() => (desk.tool = 'hand')}>
      <Icon name="hand" size={16} /><span>Move</span>
    </button>
    <button type="button" class="tb" aria-pressed={desk.tool === 'select'} title="Select: drag around cards, then move them together" onclick={() => (desk.tool = 'select')}>
      <Icon name="select" size={16} /><span>Select</span>
    </button>
    <button type="button" class="tb" aria-pressed={desk.tool === 'box'} title="Box: drag to draw a box for a project or a label (Shift + drag on empty paper works with any tool)" onclick={() => (desk.tool = 'box')}>
      <Icon name="box" size={16} /><span>Box</span>
    </button>
    <button type="button" class="tb" aria-expanded={desk.goingTo} title="Go straight to one of your boxes" onclick={() => (desk.goingTo = !desk.goingTo)}>
      <Icon name="open" size={16} /><span>Go to</span>
    </button>
  {/if}
</div>
{#if desk.goingTo && desk.toolbox}
  <div
    class="paper goto"
    role="menu"
    tabindex="-1"
    aria-label="Go to a box"
    onkeydown={(e) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        desk.goingTo = false;
      }
    }}
  >
    {#each desk.boxes as b (b.key)}
      <button type="button" role="menuitem" class="go" onclick={() => goToBox(desk, b)}>
        <i class="gdot" style:--c={b.projectId ? projectColor(b.projectId) : 'var(--mut)'}></i>
        <span class="gname">{boxName(b)}</span>
        <span class="gcount">{b.count}</span>
      </button>
    {:else}
      <p class="gnone">No boxes yet. Use Box (or Shift + drag) to draw one.</p>
    {/each}
    <button type="button" role="menuitem" class="go all" onclick={() => ((desk.goingTo = false), fit(desk))}>
      <i class="gdot" style:--c="var(--none)"></i><span class="gname">Everything</span>
    </button>
  </div>
{/if}

<style>
  .toolbox {
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 4px;
    border-radius: 11px;
    background: var(--glass);
    box-shadow: var(--shadow);
    backdrop-filter: blur(6px);
    z-index: 4;
  }

  .toolbox .tb {
    border: 0;
    background: none;
    color: var(--ink-2);
    width: 52px;
    padding: 6px 0 4px;
    border-radius: 8px;
    display: flex;
    flex-direction: column;
    align-items: center;
    gap: 2px;
    font: 600 10.5px var(--ui);
    cursor: pointer;
  }

  .toolbox .tb.fold {
    padding: 3px 0;
  }

  .toolbox.shut .tb.fold {
    width: 26px;
  }

  .toolbox .tb:hover {
    background: color-mix(in srgb, var(--ink) 8%, transparent);
    color: var(--ink);
  }

  .toolbox .tb[aria-pressed='true'] {
    background: color-mix(in srgb, var(--accent) 15%, transparent);
    color: var(--accent);
  }

  .goto {
    position: absolute;
    left: 74px;
    top: 0;
    z-index: 5;
    width: 220px;
    max-height: 320px;
    overflow-y: auto;
    padding: 5px;
    box-shadow: var(--lift);
  }

  .go {
    display: flex;
    align-items: center;
    gap: 9px;
    width: 100%;
    border: 0;
    background: none;
    border-radius: 7px;
    padding: 7px 8px;
    font: 500 13px var(--ui);
    color: var(--ink);
    text-align: left;
    cursor: pointer;
  }

  .go:hover,
  .go:focus-visible {
    background: color-mix(in srgb, var(--accent) 12%, transparent);
  }

  .go.all {
    border-top: 1px solid var(--rule);
    border-radius: 0 0 7px 7px;
  }

  .gdot {
    width: 10px;
    height: 10px;
    border-radius: 3px;
    background: var(--c);
    flex: none;
  }

  .gname {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  .gcount {
    color: var(--mut);
    font-size: 12px;
  }

  .gnone {
    margin: 6px 8px;
    color: var(--mut);
    font-size: 12.5px;
  }
</style>
