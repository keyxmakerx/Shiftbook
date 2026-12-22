// What keeps the Desk going while it's open: reloading when the day changes, the wheel, Esc,
// and what Find asks for.
import { onMount, tick, untrack } from 'svelte';
import { zoomAt } from '../canvasView';
import { app } from '../store.svelte';
import type { Desk } from './desk.svelte';
import { tidy } from './piles';
import { toggleTimeline } from './timeline';
import { fit } from './view';

/** Call it while the Desk is being set up. */
export function keepDeskLive(desk: Desk) {
  onMount(() => {
    // Cards nobody has moved fit the Desk's width, so they are laid out again when it changes
    // (the window resized, the side panel folded away), once the resizing has settled.
    let settle: ReturnType<typeof setTimeout> | null = null;
    const watch = new ResizeObserver(() => {
      if (settle) clearTimeout(settle);
      settle = setTimeout(() => {
        if (desk.loaded && desk.deskWidth() !== desk.laidOutFor) void desk.load();
      }, 250);
    });
    if (desk.board) watch.observe(desk.board);
    return () => {
      watch.disconnect();
      if (settle) clearTimeout(settle);
    };
  });

  // The cards are always today's (the panel may show another day); reload whenever the day's
  // data changes anywhere (a notepad saved in a window counts too, so its links show straight
  // away rather than all at once later).
  $effect(() => {
    void app.changed;
    void app.entries;
    void app.tray;
    void app.inbox;
    void app.ribbon;
    untrack(() => void desk.load());
  });

  $effect(() => {
    if (!desk.linkFrom) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') {
        e.stopPropagation();
        desk.linkFrom = null;
        desk.linkMode = 'line';
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  // Esc puts a fanned-out pile back.
  $effect(() => {
    if (!desk.fanned) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || desk.linkFrom || desk.selected.size) return;
      if ((e.target as HTMLElement | null)?.closest('input, textarea, [contenteditable="true"], [role="dialog"]')) return;
      e.stopPropagation();
      desk.fanned = null;
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  $effect(() => {
    if (!desk.selected.size) return;
    const onKey = (e: KeyboardEvent) => {
      // Esc in a box (renaming a card) belongs to the box.
      if (e.key === 'Escape' && !desk.drawn && !(e.target instanceof HTMLInputElement)) {
        e.stopPropagation();
        desk.selected = new Set();
      }
    };
    window.addEventListener('keydown', onKey, true);
    return () => window.removeEventListener('keydown', onKey, true);
  });

  // The wheel (or a pinch) zooms around the pointer; Shift + wheel pans (round 14: the owner
  // expects the wheel to zoom). Dragging empty paper pans too.
  $effect(() => {
    if (!desk.board) return;
    const el = desk.board;
    const onWheel = (e: WheelEvent) => {
      // Lists over the paper (a drawer's contents, the cabinet, a slide-out) scroll themselves.
      if ((e.target as HTMLElement).closest('textarea, input, .drawer-at, .rail, .under')) return;
      e.preventDefault();
      if (e.shiftKey) {
        desk.view = { ...desk.view, x: desk.view.x - (e.deltaX || e.deltaY), y: desk.view.y - (e.deltaX ? e.deltaY : 0) };
      } else {
        const { sx, sy } = desk.boardPoint(e);
        // Lines (some mice) count as about 40 pixels each.
        const dy = e.deltaMode === 1 ? e.deltaY * 40 : e.deltaY;
        desk.view = zoomAt(desk.view, sx, sy, Math.exp(-dy * 0.0015));
      }
    };
    el.addEventListener('wheel', onWheel, { passive: false });
    return () => el.removeEventListener('wheel', onWheel);
  });

  // Find asks for Fit, Tidy or the timeline; do it once the cards are in.
  $effect(() => {
    const ask = app.deskAsk;
    if (!ask || !desk.loaded) return;
    app.deskAsk = null;
    void tick().then(() => (ask === 'fit' ? fit(desk) : ask === 'tidy' ? tidy(desk) : toggleTimeline(desk)));
  });
}
