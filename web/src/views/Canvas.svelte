<script lang="ts">
  // The Desk: the Canvas where the day happens (round 9). Your entries, Done tickets, notes
  // and Inbox scraps as cards you arrange; only where they sit is new. The
  // panel beside them, where the day is logged, is DeskPanel.
  // Step 2 adds project areas (drop a card in to give it the project), links between cards
  // (automatic and drawn) and the timeline. Step 3 (round 12) adds the toolbox: the hand
  // pans, Select rubber-bands cards that then move together, Box (or Shift + drag on empty paper)
  // draws a box that becomes a project's area or a plain labelled box; boxes fold up to a
  // coloured count. Step 4 adds piles (drop a card on a card; click to fan out) and the
  // cabinet of drawers (drag a card or pile onto one to file it off the Desk), plus Tidy into
  // stacks. The full plan is docs/CANVAS.md.
  //
  // This file puts the pieces on the board. What the Desk knows is lib/desk/desk.svelte.ts, and
  // what each part does is in the module named after it in lib/desk/.
  import { drawerAt, rectFrom } from '../lib/canvasView';
  import { areaMove, areaResize, boxForNewProject, boxForProject, boxMenu, boxWithLabel, renameBox, toggleBox } from '../lib/desk/boxes';
  import { cardDragging, lineUpCard, move } from '../lib/desk/cards';
  import { Desk, rememberDesk } from '../lib/desk/desk.svelte';
  import { addFolder, removeFolder, renameFolder } from '../lib/desk/drawers';
  import { pastedTime, pasteOnDesk, startJot } from '../lib/desk/jots';
  import { pickLinkEnd, pointAt, startAddTicket } from '../lib/desk/links';
  import { keepDeskLive } from '../lib/desk/live.svelte';
  import { cardExtra, emptyMenu } from '../lib/desk/menus';
  import { pileMenu, pileMove, renamePile } from '../lib/desk/piles';
  import { keyOf, titleOf } from '../lib/desk/refs';
  import { middle, panStart } from '../lib/desk/view';
  import { deskPanel } from '../lib/deskPanel.svelte';
  import { dayMonth, weekdayShort } from '../lib/format';
  import { app } from '../lib/store.svelte';
  import BoxPrompt from '../components/BoxPrompt.svelte';
  import Cabinet from '../components/Cabinet.svelte';
  import CanvasAreaBox from '../components/CanvasArea.svelte';
  import CanvasCard from '../components/CanvasCard.svelte';
  import CanvasPile from '../components/CanvasPile.svelte';
  import DeskFan from '../components/DeskFan.svelte';
  import DeskGuides from '../components/DeskGuides.svelte';
  import DeskJot from '../components/DeskJot.svelte';
  import DeskLinks from '../components/DeskLinks.svelte';
  import DeskPanel from '../components/DeskPanel.svelte';
  import DeskSelection from '../components/DeskSelection.svelte';
  import DeskTidy from '../components/DeskTidy.svelte';
  import DeskToolbox from '../components/DeskToolbox.svelte';
  import DeskTools from '../components/DeskTools.svelte';
  import DrawerPanel from '../components/DrawerPanel.svelte';
  import PastePrompt from '../components/PastePrompt.svelte';

  const desk = new Desk();
  rememberDesk(desk);

  // N (or anything that asks for Log work) opens the panel if it was folded away.
  $effect(() => {
    if (app.logFocus.serial > 0) deskPanel.open = true;
  });

  keepDeskLive(desk);
</script>

<svelte:window onpaste={(e) => void pasteOnDesk(desk, e)} />

<div class="desk" class:closed={!deskPanel.open} class:dragging={desk.dragging}>
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="board"
    class:panning={desk.panning}
    class:drawing={desk.mode === 'free' && desk.tool !== 'hand'}
    bind:this={desk.board}
    onpointerdown={(e) => panStart(desk, e)}
    onpointermove={(e) => {
      const p = desk.boardPoint(e);
      desk.pointer = { ...p, over: true };
    }}
    onpointerleave={() => (desk.pointer.over = false)}
    ondragstart={(e) => e.preventDefault()}
    ondblclick={(e) => {
      if ((e.target as HTMLElement).closest('.tools')) return;
      const { sx, sy } = desk.boardPoint(e);
      startJot(desk, sx, sy);
    }}
    oncontextmenu={(e) => void emptyMenu(desk, e)}
    onscroll={(e) => {
      // Focus moving to a card half off-screen would scroll the board; panning is ours.
      const el = e.currentTarget as HTMLElement;
      el.scrollLeft = 0;
      el.scrollTop = 0;
    }}
  >
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="world"
      onpointerover={(e) => pointAt(desk, e)}
      onpointerleave={() => (desk.pointed = null)}
      onfocusin={(e) => pointAt(desk, e)}
      onfocusout={() => (desk.pointed = null)}
      class:moving={!!desk.areaDrag} style:transform="translate({desk.view.x}px, {desk.view.y}px) scale({desk.view.zoom})">
      {#if desk.mode === 'free'}
        {#each desk.boxes as b, i (b.key)}
          <CanvasAreaBox
            box={desk.areaDrag?.index === i ? { ...b, x: b.x + desk.areaDrag.dx, y: b.y + desk.areaDrag.dy } : b}
            zoom={desk.view.zoom}
            onmove={(dx, dy, done) => areaMove(desk, i, dx, dy, done)}
            onresize={(w, h) => void areaResize(desk, i, w, h)}
            ontoggle={() => void toggleBox(desk, b)}
            onrename={(label) => void renameBox(desk, b, label)}
            bind:renaming={() => desk.renaming === b.key, (v) => (desk.renaming = v ? b.key : null)}
            menu={() => boxMenu(desk, b)}
          />
        {/each}
      {:else}
        {#each desk.axis as day (day.date)}
          <span class="day" style:left="{day.x}px">{weekdayShort(day.date)} {dayMonth(day.date)}</span>
        {/each}
      {/if}
      <DeskLinks {desk} />
      <DeskFan {desk} />
      {#each desk.piles as st (st.id)}
        {@const top = desk.pileMembers(st.id).at(-1)}
        {#if top}
          <CanvasPile
            pile={desk.pileAt(st)}
            {top}
            zoom={desk.view.zoom}
            fanned={desk.fanned === st.id}
            dropping={desk.hoverCard === `pile:${st.id}`}
            onmove={(x, y, at) => void pileMove(desk, st, x, y, at)}
            ondrag={(at) => {
              desk.dragging = true;
              desk.hoverDrawer = drawerAt(at.cx, at.cy);
            }}
            ontoggle={() => (desk.fanned = desk.fanned === st.id ? null : st.id)}
            onrename={(name) => void renamePile(desk, st, name)}
            bind:renaming={() => desk.renamingPile === st.id, (v) => (desk.renamingPile = v && !st.done ? st.id : null)}
            menu={() => pileMenu(desk, st)}
          />
        {/if}
      {/each}
      {#each desk.shown as card (card.kind + card.id)}
        {@const p = desk.pos(card)}
        {@const fi = desk.fan && card.stack === desk.fan.st.id ? desk.fan.members.indexOf(card) : -1}
        <CanvasCard
          {card}
          x={p.x}
          y={p.y}
          z={fi >= 0 ? 50001 + fi : undefined}
          enter={fi >= 0 && desk.fan ? { dx: desk.fan.at.x - p.x, dy: desk.fan.at.y - p.y, i: fi } : undefined}
          zoom={desk.view.zoom}
          locked={desk.mode === 'timeline'}
          linking={!!desk.linkFrom}
          selected={desk.selected.has(keyOf(card))}
          faded={app.justToday && !card.justToday}
          dropping={desk.hoverCard === keyOf(card)}
          extra={cardExtra(desk, card)}
          ondrag={(dx, dy, at) => cardDragging(desk, card, dx, dy, at)}
          onheight={(h) => {
            if (desk.heights[keyOf(card)] !== h) desk.heights[keyOf(card)] = h;
          }}
          lineUp={(x, y, on) => lineUpCard(desk, card, x, y, on)}
          onmove={(x, y, at) => void move(desk, card, x, y, at)}
          onchanged={() => void desk.load()}
          onlink={() => (desk.linkFrom = card)}
          onattach={card.tray ? () => startAddTicket(desk, card) : undefined}
          onpick={() => void pickLinkEnd(desk, card)}
        />
      {/each}
      <DeskGuides {desk} />
      <DeskJot {desk} />
    </div>
    <span class="anchor" bind:this={desk.menuAnchor} style:left="{desk.anchorAt.x}px" style:top="{desk.anchorAt.y}px"></span>
    {#if desk.band}
      {@const r = rectFrom({ x: desk.band.x0, y: desk.band.y0 }, { x: desk.band.x1, y: desk.band.y1 })}
      <span class="band" class:drawing={desk.band.drawing} style:left="{r.x}px" style:top="{r.y}px" style:width="{r.w}px" style:height="{r.h}px"></span>
    {/if}
    {#if desk.pasted && desk.pastedItems.length}
      <PastePrompt x={desk.pasted.sx} y={desk.pasted.sy} items={desk.pastedItems} onpick={(m) => void pastedTime(desk, m)} onclose={() => (desk.pasted = null)} />
    {/if}
    {#if desk.drawn}
      {@const r = desk.drawn.rect}
      <span
        class="band drawing held"
        style:left="{r.x * desk.view.zoom + desk.view.x}px"
        style:top="{r.y * desk.view.zoom + desk.view.y}px"
        style:width="{r.w * desk.view.zoom}px"
        style:height="{r.h * desk.view.zoom}px"
      ></span>
      <BoxPrompt
        x={desk.drawn.sx}
        y={desk.drawn.sy}
        inside={desk.insideDrawn.length}
        boxed={new Set(desk.areas.map((a) => a.projectId))}
        onproject={(id) => void boxForProject(desk, id)}
        onnew={(name) => void boxForNewProject(desk, name)}
        onlabel={(label) => void boxWithLabel(desk, label)}
        oncancel={() => (desk.drawn = null)}
      />
    {/if}

    {#if desk.mode === 'free'}
      <div class="rail">
        <DeskToolbox {desk} />
        <Cabinet
          drawers={desk.drawers}
          hover={desk.hoverDrawer}
          bind:open={desk.cabinet}
          peek={desk.dragging}
          opened={desk.openDrawer}
          onopen={(k) => (desk.openDrawer = desk.openDrawer === k ? null : k)}
          onaddfolder={(n) => void addFolder(desk, n)}
        />
      </div>
      {#if desk.openDrawer}
        {@const d = desk.drawers.find((x) => x.key === desk.openDrawer)}
        {#if d}
          <div class="drawer-at">
            <DrawerPanel
              drawer={d}
              putBack={() => middle(desk)}
              onclose={() => (desk.openDrawer = null)}
              onchanged={() => void desk.load()}
              onrename={(name) => void renameFolder(desk, d.key, name)}
              onremove={() => void removeFolder(desk, d.key)}
              dropping={desk.hoverDrawer === d.key}
              bind:shift={desk.drawerShift}
            />
          </div>
        {/if}
      {/if}
    {/if}
    <DeskSelection {desk} />

    {#if desk.loaded && desk.cards.length === 0 && !desk.jot}
      <div class="empty">
        <p class="big">Your Desk is clear.</p>
        <p>Log work or paste finished tickets on the right and they appear here as cards. Double-click anywhere to jot something down.</p>
      </div>
    {/if}

    <DeskTools {desk} />
    <DeskTidy {desk} />
    {#if desk.linkFrom}
      <p class="banner" role="status">
        {#if desk.linkMode === 'ticket'}
          Click the entry to add {desk.linkFrom.tray?.item.ticket ?? 'the ticket'} to · Esc to cancel
        {:else}
          Click the card to link with “{titleOf(desk.linkFrom)}” · Esc to cancel
        {/if}
      </p>
    {:else if desk.mode === 'timeline'}
      <p class="banner" role="status">The timeline: your layout is kept. Back to my layout puts every card where it was.</p>
    {/if}
    <p class="hint">Drag cards · Shift + drag a card to line it up · Shift + drag paper to draw a box · double-click to jot · scroll to zoom · Shift + scroll to pan</p>
  </div>

  <DeskPanel />
</div>

<style>
  /* Nothing on the Desk gets its text selected while a card or pile is dragged. */
  .desk.dragging {
    user-select: none;
  }

  .desk {
    position: relative;
    height: 100%;
    min-height: 420px;
    display: grid;
    grid-template-columns: minmax(0, 1fr) 376px;
    gap: 12px;
  }

  .desk.closed {
    grid-template-columns: minmax(0, 1fr) 28px;
  }

  .board {
    position: relative;
    overflow: hidden;
    container-type: inline-size;
    border-radius: 10px;
    background-color: var(--desk);
    background-image:
      radial-gradient(circle, color-mix(in srgb, var(--ink) 10%, transparent) 1px, transparent 1.5px),
      var(--grain);
    background-size:
      24px 24px,
      auto;
    box-shadow: inset 0 0 0 1px var(--rule);
    cursor: default;
    touch-action: none;
  }

  .board.panning {
    cursor: grabbing;
  }

  .board.drawing {
    cursor: crosshair;
    user-select: none;
  }

  .band {
    position: absolute;
    border: 1.5px dashed var(--accent);
    background: color-mix(in srgb, var(--accent) 7%, transparent);
    border-radius: 4px;
    pointer-events: none;
    z-index: 3;
  }

  .band.drawing {
    border-radius: 14px;
    border-width: 2px;
  }

  .rail {
    position: absolute;
    left: 12px;
    top: 12px;
    bottom: 56px;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 8px;
    z-index: 4;
    pointer-events: none;
  }

  .rail > :global(*) {
    pointer-events: auto;
  }

  .drawer-at {
    position: absolute;
    left: 194px;
    top: 12px;
    bottom: 56px;
    z-index: 6;
    display: flex;
    align-items: flex-start;
    /* Only the panel takes the pointer: cards under the empty space below it stay grabbable. */
    pointer-events: none;
  }

  .drawer-at > :global(*) {
    pointer-events: auto;
  }

  .world {
    position: absolute;
    left: 0;
    top: 0;
    width: 0;
    height: 0;
    transform-origin: 0 0;
  }

  /* While an area is dragged, its cards follow the pointer without easing. */
  .world.moving :global(.card),
  .world.moving :global(.area) {
    transition: none;
  }

  .day {
    position: absolute;
    top: 40px;
    width: 220px;
    font: 700 11px var(--ui);
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--mut);
    border-bottom: 2px solid color-mix(in srgb, var(--ink) 15%, transparent);
    padding-bottom: 4px;
  }

  .banner {
    position: absolute;
    left: 50%;
    top: 12px;
    transform: translateX(-50%);
    margin: 0;
    padding: 6px 14px;
    border-radius: 9px;
    background: var(--ink);
    color: var(--paper);
    font-size: 12.5px;
    box-shadow: var(--shadow);
    white-space: nowrap;
    pointer-events: none;
  }

  .anchor {
    position: absolute;
    width: 1px;
    height: 1px;
    pointer-events: none;
  }

  .empty {
    position: absolute;
    inset: 0;
    display: grid;
    place-content: center;
    text-align: center;
    color: var(--mut);
    padding: 24px;
    pointer-events: none;
  }

  .empty p {
    margin: 4px auto;
    max-width: 30rem;
  }

  .empty .big {
    font: 600 22px var(--display);
    color: var(--ink-2);
  }

  /* The hint shares the bottom edge with the toolbar; it steps aside when there's no room. */
  @container (max-width: 1180px) {
    .hint {
      display: none;
    }
  }

  .hint {
    position: absolute;
    right: 12px;
    bottom: 10px;
    margin: 0;
    font-size: 11.5px;
    color: var(--mut);
    pointer-events: none;
  }

  @media (max-width: 900px) {
    .desk {
      grid-template-columns: 1fr;
      grid-template-rows: minmax(420px, 1fr) auto;
    }

    .desk.closed {
      grid-template-columns: 1fr;
    }
  }
</style>
