<script lang="ts">
  // One ticket's line for the day: tick it done, its time so far, and a click for its notepad and
  // options. There is one line for a ticket each day, however often time is logged on it (rules in
  // crates/core/src/quicklog.rs and tray.rs).
  import { api } from '../lib/api';
  import type { TrayItem } from '../lib/api';
  import { ageOf, ageWords } from '../lib/age';
  import { dayMonth, fmtMinutes, weekdayShort } from '../lib/format';
  import { paperMenu } from '../lib/menu.svelte';
  import { closePanel, openNotepad, panel, panelOpenAt, togglePanel } from '../lib/panel.svelte';
  import { repeating } from '../lib/repeating.svelte';
  import { app, attempt, projectById, projectColor } from '../lib/store.svelte';
  import { applyTray, removeTray, setTrayDone, trayMenu } from '../lib/trayActions';
  import Icon from './Icon.svelte';
  import ItemPanel from './ItemPanel.svelte';
  import TicketChip from './TicketChip.svelte';

  const STEP = 5;
  /** The most one ticket line holds, as in crates/core/src/tray.rs (which checks it). */
  const MOST = 480;

  let { item, index = 0 }: { item: TrayItem; index?: number } = $props();

  const key = $derived(`tray:${item.id}`);
  // 'row': on the Desk the same ticket's card has this key too, and only one of them opens.
  const open = $derived(panelOpenAt(key, 'row'));
  const project = $derived(projectById(item.projectId));
  const thing = $derived(item.recurringId ? repeating.items.find((r) => r.id === item.recurringId) : undefined);
  const age = $derived(item.done ? undefined : ageOf(app.ages, item.ticket));
  const menu = () => trayMenu(item, () => openNotepad(key, 'row'));

  let row: HTMLElement | undefined = $state();
  $effect(() => {
    if (app.flash.id !== item.id || !row) return;
    void app.flash.serial;
    row.classList.remove('flash');
    void row.offsetWidth;
    row.classList.add('flash');
  });

  async function step(by: number) {
    const next = Math.max(0, Math.min(MOST, item.minutes + by));
    if (next !== item.minutes) await applyTray(await attempt(() => api.traySetMinutes(item.id, next)));
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div
  class="line rise"
  class:opened={open}
  style:--i={index}
  bind:this={row}
  use:paperMenu={menu}
  tabindex="-1"
  onclick={(e) => {
    if (!(e.target as HTMLElement).closest('button, a')) togglePanel(key, false, 'row');
  }}
>
  <button
    type="button"
    class="tick"
    class:done={item.done}
    title={item.done ? 'Done. Click if it is still open.' : 'Still open. Click when it is done.'}
    aria-label={item.done ? `${item.ticket} is done; mark it still open` : `${item.ticket} is still open; mark it done`}
    aria-pressed={item.done}
    onclick={() => void setTrayDone(item, !item.done)}
  >
    {#if item.done}<Icon name="check" size={12} />{/if}
  </button>
  <span class="what">
    <TicketChip
      number={item.ticket}
      links={item.links}
      color={project ? projectColor(item.projectId) : 'var(--accent)'}
      onRemove={() => void removeTray(item)}
      removeLabel="Take off this day"
    />
    {#if project || thing || item.note || (age && age.days > 0)}
      <small>
        {#if project}<span style:color={projectColor(item.projectId)}>{project.name}</span>{/if}
        {#if thing}<span class="rep">⟳ {thing.name}</span>{/if}
        {#if age && age.days > 0}
          <span class="age" class:stale={age.stale} title="Open since {weekdayShort(age.since)} {dayMonth(age.since)}">{ageWords(age)}</span>
        {/if}
        {#if item.note}<span class="note" title={item.note}>✎ {item.note.split('\n')[0]}</span>{/if}
      </small>
    {/if}
  </span>
  <span class="stepper" role="group" aria-label="Time on {item.ticket}">
    <button type="button" aria-label="{STEP} minutes less" onclick={() => void step(-STEP)} disabled={item.minutes === 0}>
      <Icon name="minus" size={13} />
    </button>
    <span class="mono val">{fmtMinutes(item.minutes)}</span>
    <button type="button" aria-label="{STEP} minutes more" onclick={() => void step(STEP)}>
      <Icon name="plus" size={13} />
    </button>
  </span>
  <button
    type="button"
    class="x"
    aria-label="Notepad and options for {item.ticket}"
    title="Notepad and options"
    aria-expanded={open}
    onclick={() => togglePanel(key, false, 'row')}
  >
    <Icon name="more" size={14} />
  </button>
</div>
{#if open}
  <div class="under">
    <ItemPanel tray={item} {menu} focusPad={panel.focusPad} onclose={closePanel} />
  </div>
{/if}

<style>
  .line {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto auto;
    align-items: center;
    gap: 8px;
    padding: 6px 4px;
    border-radius: 8px;
    cursor: pointer;
    outline-offset: -2px;
  }

  .line:hover {
    background: color-mix(in srgb, var(--ink) 4%, transparent);
  }

  .line.opened {
    background: color-mix(in srgb, var(--accent) 7%, transparent);
    border-radius: 8px 8px 0 0;
  }

  .under {
    margin: 0 0 6px;
  }

  .line:global(.flash) {
    animation: flash calc(1.2s * var(--m)) var(--ease);
  }

  @keyframes flash {
    0% {
      background: color-mix(in srgb, var(--accent) 26%, transparent);
    }
    100% {
      background: transparent;
    }
  }

  .tick {
    width: 18px;
    height: 18px;
    padding: 0;
    border-radius: 50%;
    border: 2px dashed var(--warn);
    background: none;
    color: #fff;
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .tick.done {
    border: 2px solid var(--ok);
    background: var(--ok);
  }

  .tick:hover {
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--ok) 20%, transparent);
  }

  .what {
    min-width: 0;
    display: flex;
    flex-direction: column;
    align-items: flex-start;
    gap: 2px;
  }

  small {
    display: flex;
    gap: 8px;
    max-width: 100%;
    font-size: 12px;
    color: var(--mut);
    white-space: nowrap;
  }

  small > span {
    flex: none;
  }

  small > .note {
    flex: 0 1 auto;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
  }

  .rep {
    color: var(--rep);
  }

  /* Open long enough to stand out (Settings → Your day sets the days). */
  .age.stale {
    color: var(--warn);
    font-weight: 700;
  }

  .stepper {
    display: inline-flex;
    align-items: center;
    border: 1px solid var(--rule);
    border-radius: 7px;
    background: var(--paper);
  }

  .stepper button,
  .x {
    border: 0;
    background: none;
    color: var(--ink-2);
    width: 24px;
    height: 26px;
    display: grid;
    place-items: center;
    cursor: pointer;
    border-radius: 6px;
  }

  .stepper button:hover:not(:disabled),
  .x:hover {
    background: color-mix(in srgb, var(--ink) 8%, transparent);
    color: var(--ink);
  }

  .stepper button:disabled {
    opacity: 0.35;
    cursor: default;
  }

  .val {
    min-width: 34px;
    text-align: center;
    white-space: nowrap;
    font-size: 12px;
    font-weight: 700;
  }
</style>
