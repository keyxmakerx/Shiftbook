<script lang="ts">
  // The Archive's button, down the left of the Desk: drop a card on it to put it away, click it
  // to see what's inside. Putting away only tidies: things in the Archive stay in Find and
  // count on the timesheet.
  import Icon from './Icon.svelte';

  let {
    count,
    hover,
    open,
    dragging,
    ontoggle,
  }: {
    /** How many things are in it. */
    count: number;
    /** Something is being dragged over it. */
    hover: boolean;
    /** Its panel is open. */
    open: boolean;
    /** Something is being dragged: it stands out as a place to drop it. */
    dragging: boolean;
    ontoggle: () => void;
  } = $props();
</script>

<button
  type="button"
  class="archive"
  class:hover
  class:dragging
  data-archive
  aria-expanded={open}
  title="Drop a card here to put it away · click to see what's inside"
  onclick={ontoggle}
>
  <Icon name="archive" size={14} />
  <span>Archive</span>
  {#if count}<span class="n">{count}</span>{/if}
</button>

<style>
  .archive {
    display: flex;
    align-items: center;
    gap: 7px;
    padding: 8px 11px;
    border: 0;
    border-radius: 11px;
    background: var(--glass);
    box-shadow: var(--shadow);
    backdrop-filter: blur(6px);
    color: var(--ink-2);
    font: 600 12.5px var(--ui);
    cursor: pointer;
    transition:
      transform calc(0.2s * var(--m)) var(--spring),
      box-shadow 0.2s;
  }

  .archive[aria-expanded='true'] {
    color: var(--accent);
  }

  .archive.dragging {
    box-shadow:
      0 0 0 1.5px color-mix(in srgb, var(--accent) 55%, transparent),
      var(--shadow);
  }

  .archive.hover {
    transform: translateX(6px);
    box-shadow:
      0 0 0 2px var(--accent),
      var(--lift);
  }

  .n {
    font: 700 11px var(--mono);
    color: var(--mut);
  }

  @media (prefers-reduced-motion: reduce) {
    .archive {
      transition: none;
    }
  }
</style>
