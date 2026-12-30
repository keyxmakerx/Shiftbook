<script lang="ts">
  // A timesheet code picker. Codes can be long ("Operations › Phase 2 - Infrastructure
  // maintenance and patching"), so the select never grows past its box. When the box is too
  // narrow for the chosen code, it is written out in full underneath, where it wraps.
  import { app } from '../lib/store.svelte';
  import type { TimesheetCode } from '../lib/api';

  let {
    value,
    label,
    empty = 'No code',
    onchange,
  }: {
    /** The chosen code id, or null for the empty choice. */
    value: string | null;
    /** What the select is for, read out by screen readers. */
    label: string;
    /** The words for the empty choice, e.g. "Unassigned" or "Use the usual code (…)". */
    empty?: string;
    onchange: (codeId: string | null) => void;
  } = $props();

  function full(c: TimesheetCode): string {
    return c.area ? `${c.area} › ${c.code}` : c.code;
  }

  // Hidden codes are only offered when already chosen.
  const choices = $derived(app.codes.filter((c) => !c.hidden || c.id === value));
  const chosen = $derived(app.codes.find((c) => c.id === value) ?? null);
  const shown = $derived(chosen ? full(chosen) : empty);

  // The code is measured on a hidden copy, because how much fits depends on the box and the
  // text size. A select's own width says nothing about the text it cuts off.
  let boxWidth = $state(0);
  let textWidth = $state(0);
  // The select's own padding (10px, and 30px for the arrow), with a little to spare.
  const PADDING = 44;
  const cutOff = $derived(boxWidth > 0 && textWidth + PADDING > boxWidth);
</script>

<div class="code-pick" bind:clientWidth={boxWidth}>
  <span class="measure" aria-hidden="true"><span bind:clientWidth={textWidth}>{shown}</span></span>
  <select
    class="text-in"
    value={value ?? ''}
    aria-label={label}
    title={shown}
    onchange={(e) => onchange((e.currentTarget as HTMLSelectElement).value || null)}
  >
    <option value="">{empty}</option>
    {#each choices as c (c.id)}
      <option value={c.id}>{full(c)}</option>
    {/each}
  </select>
  {#if cutOff}
    <span class="full" aria-hidden="true">{shown}</span>
  {/if}
</div>

<style>
  .code-pick {
    flex: 1 1 240px;
    min-width: 0;
    max-width: 100%;
    display: flex;
    flex-direction: column;
    gap: 3px;
    position: relative;
  }

  .measure {
    position: absolute;
    inset: 0;
    overflow: hidden;
    visibility: hidden;
    pointer-events: none;
    white-space: nowrap;
  }

  .measure > span {
    display: inline-block;
  }

  select {
    width: 100%;
    max-width: 100%;
    text-overflow: ellipsis;
    white-space: nowrap;
    overflow: hidden;
  }

  .full {
    font-size: 12px;
    color: var(--ink-2);
    white-space: normal;
    overflow-wrap: anywhere;
    padding: 0 2px;
  }
</style>
