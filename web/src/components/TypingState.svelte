<script lang="ts">
  // The line under a notepad that says whether it is saved (round 28). When the text was changed
  // somewhere else meanwhile it asks which to keep; when it can't be saved it says why.
  import type { Typing } from '../lib/typing.svelte';

  let { typing, idle = '' }: { typing: Typing; idle?: string } = $props();
</script>

{#if typing.clash !== null}
  <span class="ts ask" role="alert">
    Changed somewhere else since you opened this.
    <button type="button" onclick={() => typing.keepBoth()}>Keep both</button>
    <button type="button" onclick={() => typing.keepMine()}>Keep mine</button>
    <button type="button" onclick={() => typing.useNewer()}>Use the newer one</button>
  </span>
{:else if typing.problem}
  <span class="ts ask" role="alert"><b>Not saved.</b> {typing.problem} Your words are kept here.</span>
{:else}
  <span class="ts" aria-live="polite">
    {typing.status === 'waiting' || typing.status === 'saving' ? 'Saving…' : typing.status === 'saved' ? 'Saved' : idle}
  </span>
{/if}

<style>
  .ts {
    font-size: 12px;
    color: var(--mut);
    font-weight: 400;
    letter-spacing: 0;
    text-transform: none;
  }

  .ask {
    color: var(--ink);
  }

  .ask button {
    font: inherit;
    color: var(--accent);
    background: none;
    border: 0;
    padding: 0 4px;
    text-decoration: underline;
    cursor: pointer;
  }
</style>
