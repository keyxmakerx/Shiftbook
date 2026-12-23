<script lang="ts">
  // The Done today pile (round 14): the tickets ticked done today gather here by themselves. It
  // shows its top card with the rest as sheets behind and a count. Click it to fan the cards out
  // (drag one away to take it off); drag it to move it, or onto the Archive to put them all away.
  // Right-click for its paper menu.
  import type { CanvasCard, DonePile } from '../lib/api';
  import { paperMenu, type MenuSpec } from '../lib/menu.svelte';
  import { dragButton } from '../lib/rightDrag';

  let {
    pile,
    top,
    zoom,
    fanned,
    onmove,
    ondrag,
    ontoggle,
    menu,
  }: {
    pile: DonePile;
    /** The card on top, shown as the pile's face. */
    top: CanvasCard;
    zoom: number;
    /** Its cards are spread out beside it. */
    fanned: boolean;
    /** Dropped at a new spot (canvas units), with the pointer's screen point. */
    onmove: (x: number, y: number, at: { cx: number; cy: number }) => void;
    /** Being dragged, with the pointer's screen point. */
    ondrag: (at: { cx: number; cy: number }) => void;
    ontoggle: () => void;
    menu: () => MenuSpec;
  } = $props();

  let drag = $state<{ dx: number; dy: number } | null>(null);
  let el: HTMLElement | undefined = $state();

  function down(e: PointerEvent) {
    if (!dragButton(e)) return;
    e.stopPropagation();
    // No text selection or browser drag from a pile (see CanvasCard).
    e.preventDefault();
    window.getSelection()?.removeAllRanges();
    el?.focus({ preventScroll: true });
    const start = { x: e.clientX, y: e.clientY };
    let moved = false;
    el?.setPointerCapture(e.pointerId);
    const move = (m: PointerEvent) => {
      if (!moved && Math.hypot(m.clientX - start.x, m.clientY - start.y) < 4) return;
      moved = true;
      drag = { dx: (m.clientX - start.x) / zoom, dy: (m.clientY - start.y) / zoom };
      ondrag({ cx: m.clientX, cy: m.clientY });
    };
    const up = (u: PointerEvent) => {
      el?.removeEventListener('pointermove', move);
      el?.removeEventListener('pointerup', up);
      el?.removeEventListener('pointercancel', up);
      if (moved && drag) onmove(Math.round(pile.x + drag.dx), Math.round(pile.y + drag.dy), { cx: u.clientX, cy: u.clientY });
      // A right-click that didn't move is for the menu, not for fanning the pile.
      else if (e.button === 0) ontoggle();
      drag = null;
    };
    el?.addEventListener('pointermove', move);
    el?.addEventListener('pointerup', up);
    el?.addEventListener('pointercancel', up);
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_tabindex -->
<div
  data-pile
  class="pile"
  class:lifted={!!drag}
  class:fanned
  bind:this={el}
  style:left="{pile.x + (drag?.dx ?? 0)}px"
  style:top="{pile.y + (drag?.dy ?? 0)}px"
  style:z-index={drag ? 99999 : 50000}
  role="button"
  tabindex="0"
  aria-expanded={fanned}
  aria-label="Done today, a pile of {pile.count} {pile.count === 1 ? 'card' : 'cards'}"
  title="Tickets you ticked done today. Click to fan out · drag to move · they leave the Desk at the end of the day"
  onpointerdown={down}
  ondblclick={(e) => e.stopPropagation()}
  onkeydown={(e) => {
    if (e.target === el && (e.key === 'Enter' || e.key === ' ')) {
      e.preventDefault();
      ontoggle();
    }
  }}
  use:paperMenu={menu}
>
  <span class="sheet s2" aria-hidden="true"></span>
  <span class="sheet s1" aria-hidden="true"></span>
  <div class="face paper">
    <span class="kind">Ticket</span>
    <span class="title">{top.tray?.item.ticket ?? ''}</span>
    <!-- The pile's name sits in the face's empty lower part (round 19), with the count beside it. -->
    <span class="foot">
      <span class="nm">Done today</span>
      <span class="count" aria-hidden="true">{pile.count}</span>
    </span>
  </div>
</div>

<style>
  .pile {
    position: absolute;
    width: 220px;
    height: 96px;
    cursor: grab;
    user-select: none;
    touch-action: none;
    transition:
      left calc(0.45s * var(--m)) var(--ease),
      top calc(0.45s * var(--m)) var(--ease);
  }

  .pile.lifted {
    cursor: grabbing;
    transition: none;
  }

  .pile:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 4px;
    border-radius: 6px;
  }

  .sheet {
    position: absolute;
    inset: 0;
    border-radius: 5px;
    background: var(--paper);
    box-shadow: var(--shadow);
    transition: transform calc(0.3s * var(--m)) var(--spring);
  }

  .s1 {
    transform: translate(5px, 5px) rotate(1.2deg);
  }

  .s2 {
    transform: translate(10px, 10px) rotate(-1deg);
  }

  .pile:hover .s1 {
    transform: translate(7px, 7px) rotate(2deg);
  }

  .pile:hover .s2 {
    transform: translate(14px, 13px) rotate(-1.6deg);
  }

  .pile.fanned .sheet {
    transform: none;
    opacity: 0;
  }

  .face {
    position: absolute;
    inset: 0;
    border-radius: 5px;
    padding: 9px 11px;
    border-top: 3px solid var(--ok);
    display: flex;
    flex-direction: column;
    gap: 2px;
    overflow: hidden;
    box-shadow: var(--shadow);
  }

  .pile.lifted .face {
    box-shadow: var(--lift);
  }

  .pile.fanned .face {
    box-shadow:
      0 0 0 2px var(--accent),
      var(--shadow);
  }

  .kind {
    font: 700 10px var(--ui);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--mut);
  }

  .title {
    font-weight: 600;
    font-size: 13.5px;
    line-height: 1.3;
    overflow: hidden;
    display: -webkit-box;
    -webkit-line-clamp: 1;
    line-clamp: 1;
    -webkit-box-orient: vertical;
  }

  .foot {
    margin-top: auto;
    display: flex;
    align-items: center;
    gap: 8px;
    min-height: 24px;
    padding-top: 5px;
    border-top: 1px dashed color-mix(in srgb, var(--ink) 18%, transparent);
  }

  .nm {
    flex: 1;
    min-width: 0;
    font: 700 13px var(--ui);
    white-space: nowrap;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .count {
    min-width: 22px;
    text-align: center;
    border-radius: 9px;
    padding: 1px 7px;
    font: 700 11.5px var(--ui);
    background: var(--ok);
    color: var(--paper);
  }

  @media (prefers-reduced-motion: reduce) {
    .pile,
    .sheet {
      transition: none;
    }
  }
</style>
