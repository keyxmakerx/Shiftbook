<script lang="ts">
  // Words a save was refused for (round 28), when the notepad they belong to isn't on screen:
  // after a lock, say. Open shows them in their notepad again, where the reason is given.
  import type { CardKind, Draft } from '../lib/api';
  import { drafts, putDraft, removeDraft } from '../lib/drafts.svelte';
  import { copyText } from '../lib/protection.svelte';
  import { openNote } from '../lib/store.svelte';
  import { toast } from '../lib/toast.svelte';
  import { openWindow, windows } from '../lib/windows.svelte';

  // Waits for last time's windows to be back: they would replace one opened before that.
  const draft = $derived(drafts.list.find((d) => !d.place.startsWith('box:') && !drafts.open[d.place]) ?? null);
  const kind = $derived(draft?.place.split(':')[0] ?? '');
  const id = $derived(draft?.place.slice(kind.length + 1) ?? '');

  function open() {
    if (id === 'new') openNote(null);
    else openWindow(kind as CardKind, id);
  }

  async function copy(d: Draft) {
    toast((await copyText(d.body)) ? 'Copied' : "Couldn't copy here.");
  }

  function throwAway(d: Draft) {
    removeDraft(d.place);
    toast('Threw those words away', 'Undo', () => void putDraft(d));
  }
</script>

{#if draft && windows.loaded}
  {@const d = draft}
  <div class="bar" role="status">
    <span>Some of what you wrote in <b>{d.title || 'a note'}</b> isn't saved yet. It's kept here.</span>
    <span class="grow"></span>
    {#if kind !== 'ticket' && kind !== 'daily'}<button class="btn primary" type="button" onclick={open}>Open it</button>{/if}
    <button class="btn" type="button" onclick={() => void copy(d)}>Copy it</button>
    <button class="btn" type="button" onclick={() => throwAway(d)}>Throw it away</button>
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
    background: color-mix(in srgb, var(--warn) 13%, var(--paper));
    font-size: 13.5px;
  }

  .grow {
    flex: 1;
  }
</style>
