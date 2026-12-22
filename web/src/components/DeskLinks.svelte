<script lang="ts">
  // The lines between linked cards. They sit among the cards, so they pan and zoom with them.
  import type { Desk } from '../lib/desk/desk.svelte';
  import { linkLine, linkMenu, lit, why } from '../lib/desk/links';
  import { keyOf } from '../lib/desk/refs';

  let { desk }: { desk: Desk } = $props();
</script>

{#if desk.showLinks || desk.pointed}
  <svg class="links" class:pointing={!!desk.pointed} aria-hidden="true">
    {#each desk.links as l (keyOf(l.a) + '|' + keyOf(l.b))}
      {@const line = desk.showLinks || lit(desk, l) ? linkLine(desk, l) : null}
      {#if line}
        {@const d = line.d}
        <g class="link" class:drawn={l.drawn} class:ticket={l.reason?.kind === 'ticket'} class:lit={lit(desk, l)}>
          <path class="line" {d} />
          <circle class="end" cx={line.from.x} cy={line.from.y} r="3" />
          <circle class="end" cx={line.to.x} cy={line.to.y} r="3" />
        </g>
        <!-- Lines take a click or right-click. -->
        <!-- svelte-ignore a11y_no_static_element_interactions, a11y_click_events_have_key_events -->
        <path class="hit" {d} oncontextmenu={(e) => void linkMenu(desk, l, e)} onclick={(e) => void linkMenu(desk, l, e)}><title>{why(l)}</title></path>
      {/if}
    {/each}
  </svg>
{/if}

<style>
  .links {
    position: absolute;
    left: 0;
    top: 0;
    width: 1px;
    height: 1px;
    overflow: visible;
    pointer-events: none;
  }

  /* A link: a soft curve from card edge to card edge, with a dot where it meets each card. */
  .link {
    --lc: color-mix(in srgb, var(--ink) 30%, transparent);
  }

  .link.ticket {
    --lc: color-mix(in srgb, var(--accent) 60%, transparent);
  }

  .link.drawn {
    --lc: var(--accent);
  }

  .line {
    fill: none;
    stroke: var(--lc);
    stroke-width: 1.5;
    stroke-linecap: round;
    stroke-dasharray: 5 5;
  }

  .ticket .line {
    stroke-dasharray: none;
  }

  .drawn .line {
    stroke-width: 2;
    stroke-dasharray: none;
  }

  .end {
    fill: var(--lc);
  }

  .link {
    opacity: 0.45;
    transition: opacity calc(0.15s * var(--m));
  }

  .pointing .link {
    opacity: 0.15;
  }

  .pointing .link.lit {
    opacity: 1;
  }

  .link.lit .line {
    stroke-width: 2.2;
    stroke-dasharray: none;
  }

  .hit {
    fill: none;
    stroke: transparent;
    stroke-width: 14;
    pointer-events: stroke;
    cursor: pointer;
  }
</style>
