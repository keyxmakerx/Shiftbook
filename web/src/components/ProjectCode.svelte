<script lang="ts">
  // The timesheet code a project's work goes to unless an entry says otherwise. On the Projects
  // page and on the project's own page; hidden at home, where there is no timesheet.
  import { saveProject } from '../lib/projectActions';
  import { app, projectById } from '../lib/store.svelte';
  import { hasTimesheet } from '../lib/words';

  let { projectId }: { projectId: string } = $props();

  const project = $derived(projectById(projectId));
</script>

{#if project && hasTimesheet(app.prefs)}
  <label class="code">
    <span>Timesheet code</span>
    <select
      class="text-in"
      value={project.defaultTimesheetCodeId ?? ''}
      onchange={(e) => void saveProject(projectId, { defaultTimesheetCodeId: e.currentTarget.value || null })}
    >
      <option value="">No code</option>
      {#each app.codes.filter((c) => !c.hidden || c.id === project.defaultTimesheetCodeId) as c (c.id)}
        <option value={c.id}>{c.area ? `${c.area} › ` : ''}{c.code}</option>
      {/each}
    </select>
  </label>
{/if}

<style>
  .code {
    display: flex;
    align-items: center;
    gap: 8px;
    font-size: 12.5px;
    color: var(--ink-2);
    white-space: nowrap;
  }

  select {
    flex: 1;
    min-width: 0;
    font-size: 13px;
    padding: 4px 8px;
  }
</style>
