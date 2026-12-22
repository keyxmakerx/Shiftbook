<script lang="ts">
  // The guide lines while a card is lined up with Shift (round 15).
  import type { Desk } from '../lib/desk/desk.svelte';

  let { desk }: { desk: Desk } = $props();
</script>

{#each desk.guides as g, i (i)}
  <span
    class="guide {g.dir}"
    class:gap={g.gap}
    style:left="{g.dir === 'upright' ? g.at : g.from}px"
    style:top="{g.dir === 'upright' ? g.from : g.at}px"
    style:width={g.dir === 'flat' ? `${g.to - g.from}px` : null}
    style:height={g.dir === 'upright' ? `${g.to - g.from}px` : null}
    style:--w="{1.5 / desk.view.zoom}px"
    aria-hidden="true"
  ></span>
{/each}

<style>
  /* Lining up (round 15): thin red lines, dashed for edges, solid with ends for equal gaps. */
  .guide {
    position: absolute;
    z-index: 99996;
    pointer-events: none;
  }

  .guide.upright {
    width: 0;
    border-left: var(--w) dashed var(--bad);
  }

  .guide.flat {
    height: 0;
    border-top: var(--w) dashed var(--bad);
  }

  .guide.gap.flat {
    border-left: var(--w) solid var(--bad);
    border-right: var(--w) solid var(--bad);
    height: 10px;
    margin-top: -5px;
    background: linear-gradient(var(--bad), var(--bad)) center / 100% var(--w) no-repeat;
    border-top: 0;
  }

  .guide.gap.upright {
    border-top: var(--w) solid var(--bad);
    border-bottom: var(--w) solid var(--bad);
    width: 10px;
    margin-left: -5px;
    background: linear-gradient(var(--bad), var(--bad)) center / var(--w) 100% no-repeat;
    border-left: 0;
  }
</style>
