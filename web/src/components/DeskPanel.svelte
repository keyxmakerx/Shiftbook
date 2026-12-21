<script lang="ts">
  // The Desk's side panel: where the day is logged. Hours and Log work first (it must be on
  // screen when the app opens, 1100 by 760), then what the day holds, what needs you, and the
  // notes. It shows the day picked in the ribbon, today unless you pick another; the cards beside
  // it are always today's. It took over from the Day view in round 23. It folds away to give the
  // cards the whole width.
  import { untrack } from 'svelte';
  import { deskPanel } from '../lib/deskPanel.svelte';
  import { fmtMinutes, fromIso, longDay } from '../lib/format';
  import { app, ribbonDay, ribbonWeekOf } from '../lib/store.svelte';
  import { hasHome } from '../lib/words';
  import { wrapupDue } from '../lib/wrapupState.svelte';
  import DayList from './DayList.svelte';
  import DeskNotes from './DeskNotes.svelte';
  import Icon from './Icon.svelte';
  import LogWork from './LogWork.svelte';
  import NeedsYou from './NeedsYou.svelte';
  import WhereWasI from './WhereWasI.svelte';
  import WrapUp from './WrapUp.svelte';

  // The wrap-up on top (round 21): the rest of the panel folds while it waits, unless you are
  // typing in it at that moment (nothing folds away under your fingers) or you show it again.
  // An empty day folds nothing: Log work has to be there to have something to wrap up.
  const wrapping = $derived(
    app.selected === app.today && wrapupDue() && (app.entries.length > 0 || (app.tray?.items.length ?? 0) > 0),
  );
  // On a day with nothing logged (a first evening, say) the wrap-up waits under Log work, unless
  // it was asked for.
  const wrapFirst = $derived(wrapping || app.wrapupNow === app.today);
  let unfolded = $state(false);
  let restEl: HTMLElement | undefined = $state();
  $effect(() => {
    const on = wrapping;
    untrack(() => {
      unfolded = on && !!restEl?.contains(document.activeElement);
    });
  });

  const isToday = $derived(app.selected === app.today);
  const minutes = $derived(ribbonDay(app.selected)?.minutes ?? 0);
  const week = $derived(ribbonWeekOf(app.selected)?.minutes ?? 0);
  /** The day's target from Settings → Your day (Monday first); 8 h until it's set. */
  const target = $derived(app.prefs?.dayTargets[(fromIso(app.selected).getDay() + 6) % 7] ?? 480);
  // Home with no hours to aim for (round 15): count what got done instead.
  const countDone = $derived(hasHome(app.prefs?.useMode) && !target);
  const done = $derived(app.entries.filter((e) => !e.isTray).length);
</script>

<aside class="side" aria-label={isToday ? 'Today' : longDay(app.selected)}>
  <button
    type="button"
    class="toggle"
    aria-expanded={deskPanel.open}
    onclick={() => (deskPanel.open = !deskPanel.open)}
    title={deskPanel.open ? 'Hide the panel' : 'Show the panel'}
  >
    <Icon name={deskPanel.open ? 'right' : 'left'} size={14} />
  </button>
  {#if deskPanel.open}
    <div class="stack">
      <!-- At wrap-up time the wrap-up goes on top and the rest folds away, until Done for the day
           or Not today (round 21: it used to turn up below the fold). -->
      {#if wrapFirst}<WrapUp />{/if}
      {#if wrapping}
        <button type="button" class="folded" aria-expanded={unfolded} onclick={() => (unfolded = !unfolded)}>
          <span>{unfolded ? 'Log work and the day' : 'Log work and the day are folded while you wrap up'}</span>
          <b>{unfolded ? 'Fold away' : 'Show them'}</b>
        </button>
      {/if}
      <div class="rest" bind:this={restEl} hidden={wrapping && !unfolded}>
        <section class="paper logging" class:other={!isToday} aria-label="Log work">
          <div class="hours">
            {#if countDone}
              <span><b class="big">{done}</b> {done === 1 ? 'thing' : 'things'} done {isToday ? 'today' : 'this day'}</span>
            {:else}
              <span><b class="big">{fmtMinutes(minutes)}</b> {target ? `of ${fmtMinutes(target)} ` : ''}{isToday ? 'today' : 'this day'}</span>
              <span class="week">{fmtMinutes(week)} {isToday ? 'this' : 'that'} week</span>
            {/if}
          </div>
          {#if !countDone && target}
            <div class="bar" aria-hidden="true"><i style:width="{Math.min(100, (minutes / target) * 100)}%"></i></div>
          {/if}
          <LogWork plain />
        </section>
        <WhereWasI />
        <DayList />
        <NeedsYou />
        <div>
          <button type="button" class="folded" aria-expanded={deskPanel.notes} onclick={() => (deskPanel.notes = !deskPanel.notes)}>
            <span>Notes: a quick jot, today's note, meetings</span>
            <b>{deskPanel.notes ? 'Hide' : 'Show'}</b>
          </button>
          {#if deskPanel.notes}<div class="notes"><DeskNotes /></div>{/if}
        </div>
        {#if !wrapFirst}<WrapUp />{/if}
      </div>
    </div>
  {/if}
</aside>

<style>
  .side {
    position: relative;
    min-height: 0;
    overflow: auto;
  }

  .toggle {
    position: absolute;
    left: 0;
    top: 0;
    z-index: 2;
    width: 26px;
    height: 26px;
    border: 1px solid var(--rule);
    border-radius: 7px;
    background: var(--paper);
    color: var(--ink-2);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .stack {
    display: flex;
    flex-direction: column;
    gap: 12px;
    /* Room for the toggle on the left, and for the cards' shadows. */
    padding: 0 4px 8px 32px;
  }

  .rest {
    display: flex;
    flex-direction: column;
    gap: 12px;
  }

  .rest[hidden] {
    display: none;
  }

  .folded {
    width: 100%;
    display: flex;
    justify-content: space-between;
    align-items: center;
    gap: 10px;
    padding: 9px 14px;
    border: 1px dashed var(--rule);
    border-radius: 10px;
    background: none;
    color: var(--mut);
    font: inherit;
    font-size: 13px;
    text-align: left;
    cursor: pointer;
  }

  .folded b {
    color: var(--ink);
    white-space: nowrap;
  }

  .folded:hover,
  .folded:focus-visible {
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }

  .logging {
    padding: 12px;
    display: flex;
    flex-direction: column;
    gap: 8px;
  }

  /* Another day than today is open: the same colour as the strip that says so. */
  .logging.other {
    box-shadow:
      inset 0 3px 0 var(--warn),
      var(--shadow);
  }

  .hours {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: 2px 12px;
    padding: 0 4px;
    color: var(--ink-2);
    font-size: 13.5px;
  }

  .big {
    font: 700 24px var(--mono);
    letter-spacing: -0.02em;
    color: var(--ink);
  }

  .week {
    color: var(--mut);
    font-size: 12.5px;
  }

  .bar {
    height: 5px;
    margin: 0 4px;
    border-radius: 3px;
    background: color-mix(in srgb, var(--ink) 9%, transparent);
    overflow: hidden;
  }

  .bar i {
    display: block;
    height: 100%;
    border-radius: 3px;
    background: var(--ok);
    transition: width calc(0.4s * var(--m)) var(--ease);
  }

  .notes {
    margin-top: 8px;
  }
</style>
