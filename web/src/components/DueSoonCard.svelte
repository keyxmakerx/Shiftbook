<script lang="ts">
  // Due today on the Desk (round 15; only what's due now since round 22, earlier warnings are in
  // the bell): repeating things that are late, due today or need a new expiry date, each with Done (or New date…) and Open. Things that expire get Start renewal,
  // which opens Log work filed under the thing, and Renewed…. Hidden when nothing needs doing.
  import { markDone, openRepeating, refreshRepeating, repeating, startWork } from '../lib/repeating.svelte';
  import { app, setView } from '../lib/store.svelte';
  import Icon from './Icon.svelte';

  const now = $derived(repeating.items.filter((r) => r.onDesk));
  const due = $derived(now.slice(0, 5));
  const more = $derived(now.length - due.length);

  // On the Desk's first showing, and again when a new day makes new things due.
  $effect(() => {
    void app.today;
    void refreshRepeating();
  });
</script>

{#if due.length > 0}
  <section class="paper due" aria-label="Due today">
    <h3><Icon name="repeat" size={16} /> Due today</h3>
    <ul>
      {#each due as r (r.id)}
        <li class:late={r.state === 'overdue'}>
          <span class="t">
            <b title={r.name}>{r.name}</b>
            <small>{r.state === 'renewed' ? 'put in the new expiry date' : r.dueWords}</small>
          </span>
          {#if r.state === 'renewed'}
            <button type="button" class="btn" onclick={() => openRepeating(r.id, true)}>New date…</button>
          {:else if r.expires}
            <button type="button" class="btn rep" onclick={() => startWork(r)}>Start renewal</button>
            <button type="button" class="btn" onclick={() => openRepeating(r.id, true)}>Renewed…</button>
            <button type="button" class="ib" aria-label="Open {r.name}" title="Open" onclick={() => openRepeating(r.id)}>
              <Icon name="open" size={14} />
            </button>
          {:else}
            <button type="button" class="btn primary" onclick={() => void markDone(r.id, r.name)}>✓ Done</button>
            <button type="button" class="ib" aria-label="Open {r.name}" title="Open" onclick={() => openRepeating(r.id)}>
              <Icon name="open" size={14} />
            </button>
          {/if}
        </li>
      {/each}
    </ul>
    {#if more > 0}
      <button type="button" class="linkish" onclick={() => setView('repeating')}>and {more} more…</button>
    {/if}
  </section>
{/if}

<style>
  .btn.rep {
    color: var(--rep);
    border-color: color-mix(in srgb, var(--rep) 45%, transparent);
  }

  .due {
    padding: 12px 14px;
  }

  h3 {
    margin: 0 0 8px;
    display: flex;
    align-items: center;
    gap: 6px;
    font: 650 15px var(--display);
  }

  ul {
    list-style: none;
    margin: 0;
    padding: 0;
  }

  li {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 8px;
    padding: 6px 0;
    border-bottom: 1px solid var(--rule);
  }

  li:last-child {
    border-bottom: 0;
  }

  /* The name keeps room to be read: when the buttons leave it less than about 11em they
     drop to the next line (round 21: "Wildcard cert renewal" was cut to "W…"). */
  .t {
    flex: 1 1 11em;
    min-width: min(11em, 100%);
    display: flex;
    flex-direction: column;
  }

  .t b {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }

  small {
    color: var(--mut);
    font-size: 12px;
  }

  li.late small {
    color: var(--bad);
    font-weight: 600;
  }

  .ib {
    border: 0;
    background: none;
    width: 28px;
    height: 28px;
    border-radius: 8px;
    color: var(--mut);
    display: grid;
    place-items: center;
    cursor: pointer;
  }

  .linkish {
    border: 0;
    background: none;
    padding: 6px 0 0;
    color: var(--accent);
    cursor: pointer;
    font: inherit;
    font-size: 13px;
  }
</style>
