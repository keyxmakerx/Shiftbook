<script lang="ts">
  // A new jot, typed straight onto the paper.
  import type { Desk } from '../lib/desk/desk.svelte';
  import { saveJot } from '../lib/desk/jots';
  import { todoBoxes } from '../lib/todos';

  let { desk }: { desk: Desk } = $props();
</script>

{#if desk.jot}
  <!-- svelte-ignore a11y_autofocus -->
  <textarea
    class="text-in jot"
    use:todoBoxes={{ lines: false }}
    style:left="{desk.jot.x}px"
    style:top="{desk.jot.y}px"
    bind:value={desk.jot.text}
    rows="3"
    placeholder="Jot something. Enter keeps it."
    aria-label="New jot"
    autofocus
    onpointerdown={(e) => e.stopPropagation()}
    ondblclick={(e) => e.stopPropagation()}
    onblur={() => void saveJot(desk)}
    onkeydown={(e) => {
      if (e.key === 'Enter' && !e.shiftKey) {
        e.preventDefault();
        (e.currentTarget as HTMLTextAreaElement).blur();
      } else if (e.key === 'Escape') {
        // Esc closes an empty jot; one with words in it is kept (leaving the box
        // keeps it, and the toast has Undo). Typed words are never thrown away.
        e.stopPropagation();
        if (desk.jot?.text.trim()) (e.currentTarget as HTMLTextAreaElement).blur();
        else desk.jot = null;
      }
    }}
  ></textarea>
{/if}

<style>
  .jot {
    position: absolute;
    width: 220px;
    font: 13.5px/1.45 var(--ui);
    box-shadow: var(--lift);
    border-top: 3px solid #de9930;
    resize: none;
    z-index: 100000;
  }
</style>
