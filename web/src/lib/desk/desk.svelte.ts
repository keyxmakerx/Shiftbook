// What the Desk knows: its cards, boxes, piles, drawers and links, where you're looking, and
// what's being dragged.
import {
  START,
  type CanvasView,
  areaAt,
  cardIn,
  CARD_H,
  CARD_W,
  deskBoxes,
  fanSheet,
  fanSpots,
  openingView,
  panToShow,
  type DeskBox,
  type Guide,
  type Rect,
} from '../canvasView';
import {
  api,
  type CanvasArea,
  type CanvasCard as Card,
  type CanvasDrawer,
  type CanvasLabel,
  type CanvasLink,
  type CanvasStack,
  type TrayItem,
} from '../api';
import { canMerge } from '../entryActions';
import { app, attempt, ribbonWeekOf } from '../store.svelte';
import { pins } from '../pins.svelte';
import { canPutAway, tidyCandidates } from '../putAway';
import { keyOf } from './refs';
import { everything, glide, todaysSpots } from './view';

// Where you left the view, the links switch and the toolbox, kept while the app
// is open.
let lastView: CanvasView = START;
// Link lines start hidden (the daily-use review, 10 Nov): a card's lines show while you point
// at it, and View has "Show all link lines".
let linksShown = false;
let lastTool: 'hand' | 'select' | 'box' = 'hand';
let toolboxOpen = true;
let cabinetShown = false;
/** The Desk has opened on what's on it once since the app started. */
let opened = false;

/** Everything the Desk is showing right now. The parts of the Desk share one of these: the
 *  modules beside this file change it, and the components (views/Canvas and the Desk… ones)
 *  draw it. */
export class Desk {
  cards = $state<Card[]>([]);
  areas = $state<CanvasArea[]>([]);
  labels = $state<CanvasLabel[]>([]);
  stacks = $state<CanvasStack[]>([]);
  drawers = $state<CanvasDrawer[]>([]);
  /** The pile spread out beside itself, if any. */
  fanned = $state<string | null>(null);
  /** The drawer or the card something is being dragged over. */
  hoverDrawer = $state<string | null>(null);
  hoverCard = $state<string | null>(null);
  openDrawer = $state<string | null>(null);
  renamingPile = $state<string | null>(null);
  cabinet = $state(cabinetShown);
  /** A card or pile is being dragged: the cabinet slides open to take it. */
  dragging = $state(false);
  /** Where the open drawer's panel was dragged to (kept while the app is open). */
  drawerShift = $state({ x: 0, y: 0 });
  links = $state<CanvasLink[]>([]);
  axis = $state<{ date: string; x: number }[]>([]);
  mode = $state<'free' | 'timeline'>('free');
  viewBeforeTimeline: CanvasView | null = null;
  showLinks = $state(linksShown);
  linkFrom = $state<Card | null>(null);
  /** What picking the other card does: draw a line, or add the ticket to the entry picked. */
  linkMode = $state<'line' | 'ticket'>('line');
  areaDrag = $state<{ index: number; dx: number; dy: number; members: Set<string>; piles: Set<string> } | null>(null);
  tool = $state(lastTool);
  toolbox = $state(toolboxOpen);
  /** Cards picked with Select; dragging one moves them all. */
  selected = $state(new Set<string>());
  /** The selected card being dragged and how far, so the others follow. */
  groupDrag = $state<{ key: string; dx: number; dy: number } | null>(null);
  /** Shift is held on a card being dragged: it lines up, and these guides show with what. */
  liningUp = $state(false);
  guides = $state<Guide[]>([]);
  /** A rubber band (Select) or a box being drawn (Box / Shift), in board pixels. */
  band = $state<{ x0: number; y0: number; x1: number; y1: number; drawing: boolean } | null>(null);
  /** A box just drawn, waiting for "What is this box?". */
  drawn = $state<{ rect: Rect; sx: number; sy: number } | null>(null);
  renaming = $state<string | null>(null);
  loaded = $state(false);
  view = $state<CanvasView>(lastView);
  board: HTMLElement | undefined = $state();
  menuAnchor: HTMLElement | undefined = $state();
  anchorAt = $state({ x: 0, y: 0 });
  jot = $state<{ x: number; y: number; text: string } | null>(null);
  panning = $state(false);
  /** The pointer's last spot over the Desk, in board pixels, for pasting there. */
  pointer = { sx: 0, sy: 0, over: false };
  /** Tickets just pasted on the Desk, asking "Time on them so far?". */
  pasted = $state<{ sx: number; sy: number; ids: string[] } | null>(null);
  readonly pastedItems = $derived(
    this.pasted ? this.pasted.ids.map((id) => app.tray?.items.find((i) => i.id === id)).filter((i): i is TrayItem => !!i) : [],
  );
  readonly week = $derived(ribbonWeekOf(app.today));
  /** How wide the Desk is showing. Cards nobody has moved are laid out to fit it (the rule is
   *  core's `row_cards`), so a new card starts where it can be seen. */
  readonly deskWidth = (): number | null => {
    const w = this.board ? Math.round(this.board.clientWidth) : 0;
    return w > 0 ? w : null;
  };

  /** The width the cards on screen were laid out for. */
  laidOutFor: number | null = null;
  /** The cards the Desk has shown so far, to tell when one is new. */
  seen: Set<string> | null = null;

  readonly load = async () => {
    const width = this.deskWidth();
    const desk = await attempt(() => api.canvas(app.today, width));
    if (desk) {
      // A card that has just appeared and that nobody has placed: the newest is the last.
      const had = this.seen;
      const fresh = had ? desk.cards.filter((c) => !c.placed && !c.stack && !had.has(`${c.kind}:${c.id}`)) : [];
      this.seen = new Set(desk.cards.map((c) => `${c.kind}:${c.id}`));
      this.laidOutFor = width;
      this.cards = desk.cards;
      this.areas = desk.areas;
      this.labels = desk.labels;
      this.stacks = desk.stacks;
      this.drawers = desk.drawers;
      if (this.fanned && !this.stacks.some((st) => st.id === this.fanned)) this.fanned = null;
      if (this.openDrawer && !this.drawers.some((d) => d.key === this.openDrawer)) this.openDrawer = null;
      this.links = desk.links;
      this.axis = desk.axis;
      if (!opened && this.board && this.board.clientWidth > 0) {
        // The first time the Desk shows after starting, it opens at 100% on today's cards
        // (the daily-use review, 10 Nov) rather than wherever the paper's corner happens to be.
        opened = true;
        this.view = openingView(todaysSpots(this), everything(this), this.board.clientWidth, this.board.clientHeight);
      } else if (fresh.length && this.board && this.mode === 'free') {
        // A new card that landed outside what the Desk is showing: slide just far enough to
        // show it (round 19: new cards start where you can see them).
        const card = fresh[fresh.length - 1]!;
        const to = panToShow(this.view, { x: card.x, y: card.y }, this.board.clientWidth, this.board.clientHeight);
        if (to !== this.view) glide(this, to);
      }
    }
    this.loaded = true;
  };

  /** Where a card shows: its own spot, its timeline spot, and moved along with an area being
   *  dragged or the selected card being dragged. */
  readonly pos = (c: Card): { x: number; y: number } => {
    if (this.mode === 'timeline') return { x: c.timelineX, y: c.timelineY };
    if (c.stack && c.stack === this.fanned && this.fan) return this.fan.spots[this.fan.members.indexOf(c)] ?? { x: c.x, y: c.y };
    if (this.areaDrag?.members.has(keyOf(c))) return { x: c.x + this.areaDrag.dx, y: c.y + this.areaDrag.dy };
    const k = keyOf(c);
    if (this.groupDrag && this.groupDrag.key !== k && this.selected.has(k)) return { x: c.x + this.groupDrag.dx, y: c.y + this.groupDrag.dy };
    return { x: c.x, y: c.y };
  };

  readonly boxes = $derived(deskBoxes(this.areas, this.labels));
  /** The box a card sits in now (as it shows, so moves count straight away). */
  readonly boxOf = (c: Card): DeskBox | undefined => this.boxes[areaAt(this.boxes, c.x, c.y)];
  /** Cards in a folded box don't show, nor cards in a pile unless it's fanned out (the timeline
   *  shows everything). */
  readonly shown = $derived(
    this.mode === 'timeline' ? this.cards : this.cards.filter((c) => !this.boxOf(c)?.collapsed && (!c.stack || c.stack === this.fanned)),
  );
  /** A pile's cards, bottom first (the last is on top). */
  readonly pileMembers = (id: string) => this.cards.filter((c) => c.stack === id).sort((a, b) => a.z - b.z);
  readonly piles = $derived(this.mode === 'timeline' ? [] : this.stacks.filter((st) => !this.boxes[areaAt(this.boxes, st.x, st.y)]?.collapsed));
  readonly pileAt = (st: CanvasStack) =>
    this.areaDrag && this.areaDrag.piles.has(st.id) ? { ...st, x: st.x + this.areaDrag.dx, y: st.y + this.areaDrag.dy } : st;
  /** A pile's face is this tall (CanvasPile's .pile). */
  readonly PILE_H = 96;
  /** The fanned-out pile: its cards, where each shows, the sheet behind them, and the tickets
   *  on it that are still open (they can all be ticked done at once). */
  readonly fan = $derived.by(() => {
    const st = this.fanned ? this.piles.find((p) => p.id === this.fanned) : undefined;
    if (!st) return null;
    const p = this.pileAt(st);
    const members = this.pileMembers(st.id);
    const hs = members.map((c) => this.heights[keyOf(c)]);
    const spots = fanSpots(p.x, p.y, members.length, undefined, hs);
    return {
      st,
      at: { x: p.x, y: p.y },
      members,
      spots,
      sheet: fanSheet(p.x, p.y, this.PILE_H, spots, hs),
      open: members.filter((c) => c.tray && !c.tray.item.done),
    };
  });
  /** The two entries picked, when they can be merged (the same day, neither the Tickets entry). */
  readonly pickedPair = $derived.by(() => {
    if (this.selected.size !== 2) return null;
    const two = this.cards.filter((c) => this.selected.has(keyOf(c)));
    const [a, b] = [two[0]?.entry, two[1]?.entry];
    if (!a || !b || two.length !== 2 || !canMerge(a, b)) return null;
    // The one logged first keeps its name.
    return a.id < b.id ? ([a, b] as const) : ([b, a] as const);
  });
  /** The open tickets among the selected cards. */
  readonly pickedOpen = $derived(this.cards.filter((c) => this.selected.has(keyOf(c)) && c.tray && !c.tray.item.done));

  // Tidy up: put away many at once.
  tidying = $state(false);
  readonly pinnedKeys = $derived(new Set(pins.list.map((p) => `${p.kind}:${p.id}`)));
  readonly beforeToday = $derived(tidyCandidates(this.cards, app.today, this.pinnedKeys));
  readonly beforeWeek = $derived(tidyCandidates(this.cards, this.week?.weekStart ?? app.today, this.pinnedKeys));
  readonly picked = $derived(this.cards.filter((c) => this.selected.has(keyOf(c)) && canPutAway(c)));
  tidyChoice = $state<'today' | 'week' | 'picked'>('today');
  readonly tidyList = $derived(this.tidyChoice === 'today' ? this.beforeToday : this.tidyChoice === 'week' ? this.beforeWeek : this.picked);

  // Cards that show have lines, and a card in a pile that isn't fanned out has its lines go to
  // the pile, so fanning it doesn't make a bunch of lines appear at once. A folded box hides
  // its cards' lines. Lines meet each card's edge at its real height and follow a card while
  // it's being dragged.
  /** Each card's height as laid out (cards are only as tall as what's on them). */
  heights = $state<Record<string, number>>({});
  /** The card being dragged on its own and how far, so its lines come along. */
  liveDrag = $state<{ key: string; dx: number; dy: number } | null>(null);
  readonly cardRects = $derived.by(() => {
    const at = new Map<string, Rect>();
    for (const st of this.piles) {
      if (st.id === this.fanned) continue;
      const p = this.pileAt(st);
      const top = this.pileMembers(st.id).at(-1);
      const h = (top && this.heights[keyOf(top)]) || CARD_H;
      for (const c of this.pileMembers(st.id)) at.set(keyOf(c), { x: p.x, y: p.y, w: CARD_W, h });
    }
    for (const c of this.shown) {
      const k = keyOf(c);
      const p = this.pos(c);
      const d = this.liveDrag?.key === k ? this.liveDrag : { dx: 0, dy: 0 };
      at.set(k, { x: p.x + d.dx, y: p.y + d.dy, w: CARD_W, h: this.heights[k] || CARD_H });
    }
    return at;
  });

  // A card's lines show while you point at it (or a pile, or tab to one), solid. With "Show all
  // link lines" on, the others show too, faint, and fade back further while you point
  // (sign-off r16-desk-lines, look C).
  pointed = $state<string | null>(null);
  readonly boardPoint = (e: { clientX: number; clientY: number }) => {
    const r = this.board!.getBoundingClientRect();
    return { sx: e.clientX - r.left, sy: e.clientY - r.top };
  };

  readonly insideDrawn = $derived(this.drawn ? this.cards.filter((c) => cardIn(this.drawn!.rect, c.x, c.y)) : []);
  /** Counts smooth moves of the view, so a new one stops the one before. */
  gliding = 0;
  /** The toolbox's list of boxes to go to is open. */
  goingTo = $state(false);
}

/** Keep where you left the Desk while the app is open. Call it while the Desk is being set up. */
export function rememberDesk(desk: Desk) {
  $effect(() => {
    lastView = desk.view;
  });
  $effect(() => {
    linksShown = desk.showLinks;
  });
  $effect(() => {
    lastTool = desk.tool;
    toolboxOpen = desk.toolbox;
    cabinetShown = desk.cabinet;
  });
}
