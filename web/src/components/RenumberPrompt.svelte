<script lang="ts">
  // "Change ticket number…" (round 22): a box over everything for a ticket's new number,
  // when its change was cancelled and raised again under another one.
  import { focusNow } from '../lib/focus';
  import { answerRenumber, renumber } from '../lib/ticketNumbers.svelte';

  let to = $state('');

  $effect(() => {
    void renumber.serial;
    to = '';
  });

  const valid = $derived(to.trim().length > 0 && to.trim().toLowerCase() !== (renumber.from ?? '').toLowerCase());

  function ok() {
    if (valid) answerRenumber(to.trim());
  }
</script>

{#if renumber.from !== null}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="veil" onclick={() => answerRenumber(null)}></div>
  <div class="box paper" role="dialog" aria-modal="true" aria-labelledby="renumber-title">
    <h2 id="renumber-title">New number for <span class="mono">{renumber.from}</span></h2>
    <input
      class="text-in mono"
      bind:value={to}
      use:focusNow
      placeholder="e.g. CHG0012345"
      aria-label="New ticket number"
      spellcheck="false"
      autocomplete="off"
      onkeydown={(e) => {
        if (e.key === 'Enter') ok();
        else if (e.key === 'Escape') {
          e.stopPropagation();
          answerRenumber(null);
        }
      }}
    />
    <p class="hint">
      Its notepad, MOP, time and days stay with it, and the MOP's text gets the new number. {renumber.from} is kept
      under the new number, small, to copy when you need it.
    </p>
    <div class="row">
      <button type="button" class="btn" onclick={() => answerRenumber(null)}>Cancel</button>
      <button type="button" class="btn primary" disabled={!valid} onclick={ok}>Change the number</button>
    </div>
  </div>
{/if}

<style>
  .veil {
    position: fixed;
    inset: 0;
    z-index: 80;
    background: color-mix(in srgb, var(--ink) 18%, transparent);
  }

  .box {
    position: fixed;
    z-index: 81;
    left: 50%;
    top: 30%;
    transform: translateX(-50%);
    width: min(380px, calc(100% - 32px));
    padding: 16px 18px;
    border-radius: 12px;
    box-shadow: var(--lift);
    display: flex;
    flex-direction: column;
    gap: 10px;
  }

  h2 {
    margin: 0;
    font: 700 17px var(--display);
  }

  .hint {
    margin: 0;
    font-size: 12.5px;
    color: var(--mut);
  }

  .row {
    display: flex;
    justify-content: flex-end;
    gap: 8px;
  }
</style>
