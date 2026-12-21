<script lang="ts">
  // Settings → Backups: save a backup now, see the automatic ones, and restore one.
  import RestoreBackup from '../../components/RestoreBackup.svelte';
  import { api } from '../../lib/api';
  import { bell } from '../../lib/bell.svelte';
  import { toIsoDate } from '../../lib/dates';
  import { attempt } from '../../lib/store.svelte';
  import { toast } from '../../lib/toast.svelte';

  let saving = $state(false);

  // The bell already knows whether the last automatic backup failed, and why.
  const failed = $derived(bell.items.map((i) => i.about).find((a) => a.kind === 'backup_failed'));

  async function backupNow() {
    if (saving) return;
    saving = true;
    const name = await attempt(() => api.backupNow(toIsoDate(new Date())));
    saving = false;
    if (name) toast(`Backup saved as “${name}”.`);
  }
</script>

{#if failed}
  <article class="paper cz-card failed" role="status">
    {#if failed.damaged}
      <h3>Part of your data file is damaged</h3>
      <p>
        Shiftbook can't read all of it, so it can't make new backups. Restore a backup from before
        this happened, using the list below. The damaged file is kept.
      </p>
    {:else}
      <h3>Your automatic backup didn't save</h3>
      <p>
        Your work is saved, but there is no new backup of it. The disk may be full. Shiftbook tries
        again the next time you unlock it.
      </p>
    {/if}
  </article>
{/if}

<article class="paper cz-card">
  <h3>Back up now</h3>
  <p class="sub">
    Save a backup file wherever you like, such as a USB stick. Keep one away from this computer in
    case it breaks or is lost.
  </p>
  <div><button class="btn primary" type="button" onclick={backupNow} disabled={saving}>
    {saving ? 'Saving…' : 'Back up now…'}
  </button></div>
</article>

<!-- Start again with the restored data everywhere. -->
<RestoreBackup broken={failed?.damaged ?? false} onRestored={() => window.location.reload()} />

<style>
  .failed {
    border: 2px solid color-mix(in srgb, var(--bad) 55%, transparent);
  }

  .failed p {
    margin: 0;
  }
</style>
