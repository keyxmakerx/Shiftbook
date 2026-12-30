<script lang="ts">
  // The timesheet code a project's work goes to unless an entry says otherwise. On the Projects
  // page and on the project's own page; hidden at home, where there is no timesheet. The label
  // sits above the picker so the code gets the whole width: both places are narrow.
  import { saveProject } from '../lib/projectActions';
  import { app, projectById } from '../lib/store.svelte';
  import { hasTimesheet } from '../lib/words';
  import CodeSelect from './CodeSelect.svelte';

  let { projectId }: { projectId: string } = $props();

  const project = $derived(projectById(projectId));
</script>

{#if project && hasTimesheet(app.prefs)}
  <label class="code">
    <span>Timesheet code</span>
    <CodeSelect
      value={project.defaultTimesheetCodeId ?? null}
      label="Timesheet code"
      onchange={(id) => void saveProject(projectId, { defaultTimesheetCodeId: id })}
    />
  </label>
{/if}

<style>
  .code {
    display: grid;
    gap: 4px;
    font-size: 13px;
    color: var(--ink-2);
  }
</style>
