<script lang="ts">
  // Time an old timer was still holding when the timer was taken out (see heldTime.svelte.ts).
  import { fmtMinutes } from '../lib/format';
  import { held, settleHeldTime } from '../lib/heldTime.svelte';
</script>

{#if held.now}
  {@const { title, offer } = held.now}
  <div class="bar" role="status">
    <span class="what">The timer is gone, but it was still holding time for <b>{title}</b>.</span>
    <span class="grow"></span>
    <button class="btn primary" type="button" onclick={() => settleHeldTime(offer.minutes)}>Add {fmtMinutes(offer.minutes)}</button>
    {#if offer.withoutAway}
      <button class="btn" type="button" onclick={() => settleHeldTime(offer.withoutAway ?? 0)}>
        Add {fmtMinutes(offer.withoutAway)} <small>leaves out {fmtMinutes(offer.awayMinutes)} away</small>
      </button>
    {/if}
    <button class="btn" type="button" onclick={() => settleHeldTime(0)}>Don't add it</button>
  </div>
{/if}

<style>
  .bar {
    display: flex;
    align-items: center;
    gap: 10px;
    flex-wrap: wrap;
    padding: 6px 14px;
    border-bottom: 1px solid var(--rule);
    background: color-mix(in srgb, var(--accent) 13%, var(--paper));
    font-size: 13.5px;
  }

  .grow {
    flex: 1;
  }

  small {
    margin-left: 4px;
    color: var(--mut);
    font-size: 12px;
  }
</style>
