// The Desk's timeline: the same cards by day, with your own layout kept for the way back.
import { tick } from 'svelte';
import { fitAll } from '../canvasView';
import type { Desk } from './desk.svelte';

export async function toggleTimeline(desk: Desk) {
  if (desk.mode === 'free') {
    desk.viewBeforeTimeline = desk.view;
    desk.mode = 'timeline';
    await tick();
    if (desk.board) {
      desk.view = fitAll(
        desk.cards.map((c) => ({ x: c.timelineX, y: c.timelineY })),
        desk.board.clientWidth,
        desk.board.clientHeight,
      );
    }
  } else {
    desk.mode = 'free';
    if (desk.viewBeforeTimeline) desk.view = desk.viewBeforeTimeline;
  }
}
