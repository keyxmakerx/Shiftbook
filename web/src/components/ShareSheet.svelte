<script lang="ts">
  // Phone (round 15, idea C): text shared into Shiftbook from mail or a ticket app. The ticket
  // numbers are found the same way capture finds them (crates/core/src/capture.rs) and you
  // pick where it goes: the day's list, one entry, or a jot.
  import { api } from '../lib/api';
  import { launch, openCapture } from '../lib/launch.svelte';
  import { applyTray } from '../lib/trayActions';
  import { app, attempt, setView } from '../lib/store.svelte';
  import { toast } from '../lib/toast.svelte';

  type Where = 'tray' | 'entry' | 'jot';

  /** The longest note (crates/core/src/notes.rs). */
  const JOT_CHARS = 200_000;

  let tickets = $state<string[]>([]);
  let where = $state<Where>('jot');

  $effect(() => {
    const text = launch.share;
    if (text === null) return;
    tickets = [];
    where = 'jot';
    void api
      .parseCapture(text, app.today)
      .then((c) => {
        if (launch.share !== text) return;
        tickets = c.tickets;
        where = c.tickets.length ? 'tray' : 'jot';
      })
      .catch(() => undefined);
  });

  function close() {
    launch.share = null;
  }

  async function add() {
    const text = launch.share ?? '';
    close();
    if (where === 'tray') {
      await applyTray(await attempt(() => api.trayAdd(app.today, tickets.join('\n'))));
      setView('desk');
      toast(tickets.length === 1 ? `${tickets[0]} is on today's list` : `${tickets.length} tickets are on today's list`);
    } else if (where === 'entry') {
      const firstLine = text.split('\n').find((l) => l.trim()) ?? '';
      setView('desk');
      openCapture(`15m ${tickets.length ? tickets.join(' ') : firstLine.slice(0, 80)}`);
    } else {
      const body = [...text.trim()].slice(0, JOT_CHARS).join('');
      const note = await attempt(() => api.createNote({ kind: 'jot', title: '', body, projectId: null, tags: '' }));
      if (!note) return;
      app.changed++;
      toast('Kept as a jot. It’s in Notes too.', 'Undo', () => {
        void attempt(() => api.setNoteDeleted(note.id, true)).then(() => app.changed++);
      });
    }
  }
</script>

{#if launch.share !== null}
  <div class="scrim" onclick={close} aria-hidden="true"></div>
  <div class="paper sheet" role="dialog" aria-modal="true" aria-labelledby="share-head">
    <h2 id="share-head">Add to Shiftbook</h2>
    <p class="quote">{launch.share.slice(0, 240)}{launch.share.length > 240 ? '…' : ''}</p>
    {#if tickets.length}
      <p class="sub">Found {tickets.length === 1 ? '1 ticket' : `${tickets.length} tickets`} in what you shared:</p>
      <div class="chips">
        {#each tickets as t (t)}<span class="chip mono">{t}</span>{/each}
      </div>
    {/if}
    <div class="choices" role="radiogroup" aria-label="Where it goes">
      {#if tickets.length}
        <label class="choice">
          <input type="radio" name="share-where" value="tray" bind:group={where} />
          <span><b>Put on today's list</b><small>15 min each, change it later</small></span>
        </label>
      {/if}
      <label class="choice">
        <input type="radio" name="share-where" value="entry" bind:group={where} />
        <span><b>Log as one entry</b><small>Opens capture so you can set the time</small></span>
      </label>
      <label class="choice">
        <input type="radio" name="share-where" value="jot" bind:group={where} />
        <span><b>Keep the text as a jot</b><small>In Notes, for later</small></span>
      </label>
    </div>
    <div class="acts">
      <button class="btn" type="button" onclick={close}>Cancel</button>
      <button class="btn primary" type="button" onclick={() => void add()}>Add</button>
    </div>
  </div>
{/if}

<style>
  .scrim {
    position: fixed;
    inset: 0;
    z-index: 40;
    background: color-mix(in srgb, var(--desk) 40%, transparent);
  }

  .sheet {
    position: fixed;
    z-index: 41;
    left: 0;
    right: 0;
    bottom: 0;
    border-radius: 18px 18px 0 0;
    padding: 18px 16px calc(16px + env(safe-area-inset-bottom, 0px));
    display: flex;
    flex-direction: column;
    gap: 10px;
    max-height: 85vh;
    overflow-y: auto;
  }

  h2 {
    margin: 0;
    font: 650 20px var(--display);
  }

  .quote {
    margin: 0;
    padding: 8px 10px;
    border-left: 3px solid var(--rule);
    color: var(--mut);
    font-size: 13px;
    white-space: pre-line;
  }

  .sub {
    margin: 0;
    font-size: 13.5px;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 6px;
  }

  .chip {
    border: 1px solid var(--rule);
    border-radius: 999px;
    padding: 3px 9px;
    font-size: 12.5px;
  }

  .choices {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .choice {
    display: flex;
    gap: 10px;
    align-items: flex-start;
    padding: 10px;
    border: 1px solid var(--rule);
    border-radius: 10px;
    min-height: 44px;
  }

  .choice:has(input:checked) {
    border-color: var(--accent);
    background: color-mix(in srgb, var(--accent) 8%, transparent);
  }

  .choice small {
    display: block;
    color: var(--mut);
  }

  .acts {
    display: flex;
    gap: 8px;
    justify-content: flex-end;
  }

  .acts .btn {
    min-height: 44px;
    flex: 1;
  }
</style>
