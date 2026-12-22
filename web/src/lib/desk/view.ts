// Looking around the Desk: panning, zooming, Fit, going to a box, and the rubber band.
import {
  START,
  type CanvasView,
  cardIn,
  CARD_H,
  CARD_W,
  fitReadable,
  MIN_AREA,
  rectFrom,
  toCanvas,
  zoomAt,
  type DeskBox,
} from '../canvasView';
import { closePanel } from '../panel.svelte';
import { easeOut, scale as motion } from '../motion';
import { projectById } from '../store.svelte';
import { dragButton, DRAG_SLOP_PX } from '../rightDrag';
import { keyOf } from './refs';
import { askBox } from './boxes';
import type { Desk } from './desk.svelte';

/** Move the view smoothly to `to` (straight there when motion is off). */
export function glide(desk: Desk, to: CanvasView) {
  const from = desk.view;
  const ms = 320 * motion();
  const serial = ++desk.gliding;
  if (ms === 0) {
    desk.view = to;
    return;
  }
  const start = performance.now();
  const step = (now: number) => {
    if (serial !== desk.gliding) return;
    const t = easeOut((now - start) / ms);
    desk.view = { x: from.x + (to.x - from.x) * t, y: from.y + (to.y - from.y) * t, zoom: from.zoom + (to.zoom - from.zoom) * t };
    if (t < 1) requestAnimationFrame(step);
  };
  requestAnimationFrame(step);
}

/** Fit: everything in view, but no smaller than 80% so the cards stay readable. */
export function fit(desk: Desk) {
  if (!desk.board) return;
  glide(desk, fitReadable(everything(desk), desk.board.clientWidth, desk.board.clientHeight, START.x));
}

export function zoomBy(desk: Desk, factor: number) {
  if (!desk.board) return;
  desk.view = zoomAt(desk.view, desk.board.clientWidth / 2, desk.board.clientHeight / 2, factor);
}

/** Today's cards that show (from today, still open, followed up for today or pinned: the ones
 *  "Just today" keeps bright) and the Done today pile, as card-sized spots. */
export function todaysSpots(desk: Desk) {
  return [...desk.shown.filter((c) => c.justToday).map(desk.pos), ...desk.piles.filter((st) => st.done).map((st) => ({ x: st.x, y: st.y }))];
}

/** Every card and box that shows, as card-sized spots (boxes by their corners). */
export function everything(desk: Desk) {
  return [...desk.shown.map(desk.pos), ...(desk.mode === 'free' ? desk.boxes.flatMap((a) => [{ x: a.x, y: a.y }, { x: a.x + a.w - CARD_W, y: a.y + a.h - CARD_H }]) : [])];
}

export function goToBox(desk: Desk, b: DeskBox) {
  desk.goingTo = false;
  if (!desk.board) return;
  glide(desk, fitReadable([{ x: b.x, y: b.y }, { x: b.x + b.w - CARD_W, y: b.y + b.h - CARD_H }], desk.board.clientWidth, desk.board.clientHeight, START.x));
}

export const boxName = (b: DeskBox) => (b.projectId ? (projectById(b.projectId)?.name ?? 'Project') : b.label);

/** Where a card put back from a drawer lands: the middle of what you're looking at. */
export function middle(desk: Desk) {
  const at = toCanvas(desk.view, (desk.board?.clientWidth ?? 800) / 2, (desk.board?.clientHeight ?? 600) / 2);
  return { x: Math.round(at.x - CARD_W / 2), y: Math.round(at.y - CARD_H / 2) };
}

export function panStart(desk: Desk, e: PointerEvent) {
  if (!dragButton(e) || !desk.board) return;
  if ((e.target as HTMLElement).closest('.tools, .jot, .rail, .selbar, .drawer-at')) return;
  if (e.button === 2) {
    rightPan(desk, e);
    return;
  }
  desk.fanned = null;
  closePanel();
  if (desk.mode === 'free' && (desk.tool === 'box' || desk.tool === 'select' || e.shiftKey)) {
    bandStart(desk, e, desk.tool === 'box' || e.shiftKey);
    return;
  }
  if (desk.selected.size) desk.selected = new Set();
  // Dragging paper mustn't select text: a selection left behind gets dragged by the browser
  // itself the next time a card is grabbed on it, and the card sticks.
  e.preventDefault();
  window.getSelection()?.removeAllRanges();
  // That also stops the press moving focus, so a rename box being typed in is let go here.
  if (document.activeElement instanceof HTMLElement) document.activeElement.blur();
  const startView = desk.view;
  const start = { x: e.clientX, y: e.clientY };
  desk.panning = true;
  desk.board.setPointerCapture(e.pointerId);
  const moveFn = (m: PointerEvent) => {
    desk.view = { ...startView, x: startView.x + m.clientX - start.x, y: startView.y + m.clientY - start.y };
  };
  const up = () => {
    desk.panning = false;
    desk.board?.removeEventListener('pointermove', moveFn);
    desk.board?.removeEventListener('pointerup', up);
    desk.board?.removeEventListener('pointercancel', up);
  };
  desk.board.addEventListener('pointermove', moveFn);
  desk.board.addEventListener('pointerup', up);
  desk.board.addEventListener('pointercancel', up);
}

/**
 * The right button slides the Desk too when that's on (Settings → Look). Nothing else happens
 * until it moves, so a plain right-click still gets the paper's menu with the selection kept.
 */
function rightPan(desk: Desk, e: PointerEvent) {
  e.preventDefault();
  const startView = desk.view;
  const start = { x: e.clientX, y: e.clientY };
  desk.board!.setPointerCapture(e.pointerId);
  const moveFn = (m: PointerEvent) => {
    if (!desk.panning) {
      if (Math.hypot(m.clientX - start.x, m.clientY - start.y) < DRAG_SLOP_PX) return;
      desk.panning = true;
      desk.fanned = null;
      closePanel();
      window.getSelection()?.removeAllRanges();
    }
    desk.view = { ...startView, x: startView.x + m.clientX - start.x, y: startView.y + m.clientY - start.y };
  };
  const up = () => {
    desk.panning = false;
    desk.board?.removeEventListener('pointermove', moveFn);
    desk.board?.removeEventListener('pointerup', up);
    desk.board?.removeEventListener('pointercancel', up);
  };
  desk.board!.addEventListener('pointermove', moveFn);
  desk.board!.addEventListener('pointerup', up);
  desk.board!.addEventListener('pointercancel', up);
}

function bandStart(desk: Desk, e: PointerEvent, drawing: boolean) {
  // Shift + drag would otherwise select text on the page.
  e.preventDefault();
  window.getSelection()?.removeAllRanges();
  const { sx, sy } = desk.boardPoint(e);
  desk.band = { x0: sx, y0: sy, x1: sx, y1: sy, drawing };
  desk.board!.setPointerCapture(e.pointerId);
  const moveFn = (m: PointerEvent) => {
    const p = desk.boardPoint(m);
    if (desk.band) desk.band = { ...desk.band, x1: p.sx, y1: p.sy };
  };
  const up = () => {
    desk.board?.removeEventListener('pointermove', moveFn);
    desk.board?.removeEventListener('pointerup', up);
    desk.board?.removeEventListener('pointercancel', up);
    const b = desk.band;
    desk.band = null;
    if (b) bandDone(desk, b);
  };
  desk.board!.addEventListener('pointermove', moveFn);
  desk.board!.addEventListener('pointerup', up);
  desk.board!.addEventListener('pointercancel', up);
}

function bandDone(desk: Desk, b: { x0: number; y0: number; x1: number; y1: number; drawing: boolean }) {
  const rect = rectFrom(toCanvas(desk.view, b.x0, b.y0), toCanvas(desk.view, b.x1, b.y1));
  if (!b.drawing) {
    desk.selected = new Set(desk.shown.filter((c) => cardIn(rect, c.x, c.y)).map(keyOf));
    return;
  }
  // Too small to be meant as a box: a click, not a drag.
  if (rect.w * desk.view.zoom < 40 || rect.h * desk.view.zoom < 40) return;
  const sized = { ...rect, w: Math.max(MIN_AREA.w, Math.round(rect.w)), h: Math.max(MIN_AREA.h, Math.round(rect.h)), x: Math.round(rect.x), y: Math.round(rect.y) };
  askBox(desk, sized, Math.max(b.x0, b.x1) + 8, Math.min(b.y0, b.y1));
}
