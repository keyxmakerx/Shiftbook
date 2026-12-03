<script lang="ts">
  // A ticket number you can click to copy (round 22), even while Shiftbook is protected. A
  // ticket that changed number shows the number it had before, small and quiet underneath
  // ("was CHG…"); click that to copy the old one. Clicks stop here so a card or title bar
  // under it doesn't also open or start a drag.
  import { copyNumber, wasOf } from '../lib/ticketNumbers.svelte';

  let { number, showWas = true, inline = false }: { number: string; showWas?: boolean; inline?: boolean } = $props();

  const was = $derived(showWas ? wasOf(number) : []);

  function stop(e: Event) {
    e.stopPropagation();
  }
</script>

<span class="tn" class:inline>
  <button
    type="button"
    class="num mono"
    title="Click to copy {number}"
    onpointerdown={stop}
    ondblclick={stop}
    onclick={(e) => {
      stop(e);
      void copyNumber(number);
    }}>{number}</button
  >
  {#if was.length}
    <button
      type="button"
      class="was mono"
      title="{number} was {was.join(', then ')} before. Click to copy {was[was.length - 1]}"
      onpointerdown={stop}
      ondblclick={stop}
      onclick={(e) => {
        stop(e);
        void copyNumber(was[was.length - 1]!, `the old number, ${was[was.length - 1]}`);
      }}>was {was[was.length - 1]}{#if was.length > 1}<span class="more"> +{was.length - 1}</span>{/if}</button
    >
  {/if}
</span>

<style>
  .tn {
    display: inline-flex;
    flex-direction: column;
    align-items: flex-start;
    min-width: 0;
    max-width: 100%;
  }

  .tn.inline {
    flex-direction: row;
    align-items: baseline;
    gap: 6px;
  }

  button {
    all: unset;
    cursor: copy;
    max-width: 100%;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
    border-radius: 4px;
  }

  button:focus-visible {
    outline: 2px solid var(--accent);
    outline-offset: 1px;
  }

  .num {
    font: inherit;
    color: inherit;
  }

  .num:hover {
    text-decoration: underline dotted;
    text-underline-offset: 3px;
  }

  .was {
    font-size: 10.5px;
    font-weight: 400;
    line-height: 1.3;
    color: var(--mut);
    opacity: 0.8;
  }

  .was:hover {
    opacity: 1;
    text-decoration: underline dotted;
  }

  .more {
    opacity: 0.8;
  }
</style>
