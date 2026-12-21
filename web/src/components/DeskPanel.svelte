<script lang="ts">
  // The Desk's side panel: today's hours, Log work, Due soon, "Where was I?", the Tickets tray
  // and the wrap-up. It folds away to give the cards the whole width.
  import { untrack } from 'svelte';
  import { fmtMinutes, fromIso, weekdayShort } from '../lib/format';
  import { app, ribbonDay, ribbonWeekOf } from '../lib/store.svelte';
  import { hasHome } from '../lib/words';
  import { wrapupDue } from '../lib/wrapupState.svelte';
  import DueSoonCard from './DueSoonCard.svelte';
  import Icon from './Icon.svelte';
  import LogWork from './LogWork.svelte';
  import TrayCard from './TrayCard.svelte';
  import WhereWasI from './WhereWasI.svelte';
  import WrapUp from './WrapUp.svelte';

  let { open = $bindable(true) }: { open?: boolean } = $props();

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

  const today = $derived(ribbonDay(app.today));
  const week = $derived(ribbonWeekOf(app.today));
  // Home with no hours to aim for (round 15): count what got done today instead.
  const countDone = $derived(hasHome(app.prefs?.useMode) && !app.prefs?.dayTargets[(fromIso(app.selected).getDay() + 6) % 7]);
  const doneToday = $derived(app.entries.filter((e) => !e.isTray).length);
</script>

<aside class="panel" aria-label="Today">
  <button type="button" class="toggle" aria-expanded={open} onclick={() => (open = !open)} title={open ? 'Hide the panel' : 'Show the panel'}>
    <Icon name={open ? 'right' : 'left'} size={14} />
  </button>
  {#if open}
    <div class="stack">
      <div class="paper hours">
        {#if countDone}
          <div><span class="big mono">{doneToday}</span><span class="lbl">{doneToday === 1 ? 'thing' : 'things'} done {app.selected === app.today ? 'today' : weekdayShort(app.selected)}</span></div>
        {:else}
          <div><span class="big mono">{fmtMinutes(today?.minutes ?? 0)}</span><span class="lbl">today</span></div>
          <div><span class="big mono">{fmtMinutes(week?.minutes ?? 0)}</span><span class="lbl">this week</span></div>
        {/if}
      </div>
      <!-- Log work comes first: it must be on screen when the app opens (1100 by 760), and
           Due soon and Where was I? above it pushed it below the fold. -->
      <!-- At wrap-up time the wrap-up goes on top and the rest folds away, until Done for
           the day or Not today (round 21: it used to turn up below the fold). -->
      {#if wrapFirst}<WrapUp />{/if}
      {#if wrapping}
        <button type="button" class="folded" aria-expanded={unfolded} onclick={() => (unfolded = !unfolded)}>
          <span>{unfolded ? 'Log work and Tickets' : 'Log work and Tickets are folded while you wrap up'}</span>
          <b>{unfolded ? 'Fold away' : 'Show them'}</b>
        </button>
      {/if}
      <div class="rest" bind:this={restEl} hidden={wrapping && !unfolded}>
        <LogWork />
        <DueSoonCard />
        <WhereWasI />
        <TrayCard />
        {#if !wrapFirst}<WrapUp />{/if}
      </div>
    </div>
  {/if}
</aside>

<style>
  .panel {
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
    padding-left: 34px;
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

  .hours {
    display: flex;
    gap: 22px;
    padding: 12px 16px;
  }

  .hours > div {
    display: flex;
    flex-direction: column;
  }

  .hours .big {
    font-size: 22px;
    font-weight: 700;
  }

  .hours .lbl {
    font-size: 11px;
    letter-spacing: 0.08em;
    text-transform: uppercase;
    color: var(--mut);
  }
</style>
