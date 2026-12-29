<script lang="ts">
  // One custom field's settings (or a new field when `field` is null).
  import { api } from '../../lib/api';
  import type { CustomField, FieldInput } from '../../lib/api';
  import { app, attempt } from '../../lib/store.svelte';
  import { keepBox } from '../../lib/drafts.svelte';
  import { toast } from '../../lib/toast.svelte';
  import Icon from '../../components/Icon.svelte';

  let { field = null, preset = null }: { field?: CustomField | null; preset?: FieldInput | null } = $props();

  const blank: FieldInput = {
    appliesTo: 'entry',
    name: '',
    kind: 'text',
    options: '',
    linkTemplate: '',
    ticketPrefix: '',
    hidden: false,
  };

  function fromField(f: CustomField | null): FieldInput {
    if (!f) return { ...(preset ?? blank) };
    return {
      appliesTo: f.appliesTo,
      name: f.name,
      kind: f.kind,
      options: f.options.join('\n'),
      linkTemplate: f.linkTemplate ?? '',
      ticketPrefix: f.ticketPrefix ?? '',
      hidden: f.hidden,
    };
  }

  // A local copy to edit; reset when the field (or preset) changes.
  let draft = $state<FieldInput>({ ...blank });
  let shown = '';
  $effect(() => {
    const now = fromField(field);
    // Saving another field loads them all again: changes being made here stay.
    if (JSON.stringify(now) === shown) return;
    shown = JSON.stringify(now);
    draft = now;
  });

  const KIND_LABEL: Record<FieldInput['kind'], string> = {
    text: 'text',
    number: 'number',
    choice: 'choice',
    link: 'link',
  };
  const APPLIES_LABEL: Record<FieldInput['appliesTo'], string> = {
    entry: 'entries',
    ticket: 'tickets',
    project: 'projects',
  };

  /** Where this type of field can be used: your entries' details, and for links your tickets.
   *  A field made for somewhere else before keeps that choice until it's changed. */
  const places = $derived(
    (['entry', 'ticket', 'project'] as const).filter(
      (a) => a === 'entry' || (a === 'ticket' && draft.kind === 'link') || a === field?.appliesTo,
    ),
  );
  /** An older field on tickets or projects that has nowhere to be filled in. */
  const nowhere = $derived(draft.appliesTo === 'project' || (draft.appliesTo === 'ticket' && draft.kind !== 'link'));
  const PLACE_LABEL: Record<FieldInput['appliesTo'], string> = { entry: 'Entries', ticket: 'Tickets', project: 'Projects' };

  function kindChanged() {
    if (!places.includes(draft.appliesTo)) draft.appliesTo = 'entry';
  }

  const isNew = $derived(field === null);
  const dirty = $derived(JSON.stringify(draft) !== JSON.stringify(fromField(field)));
  const sample = $derived(
    draft.linkTemplate.includes('{ticket}') ? draft.linkTemplate.replace('{ticket}', `${draft.ticketPrefix || 'PROJ-'}123`) : '',
  );
  /** A link with no {ticket} in it: every matching ticket goes to the same page. */
  const portal = $derived(/^https?:\/\/\S+$/i.test(draft.linkTemplate.trim()) && !draft.linkTemplate.includes('{ticket}'));

  keepBox(
    () => `box:field:${field?.id ?? 'new'}`,
    () => (dirty ? JSON.stringify(draft) : ''),
    (kept) => {
      if (kept) draft = JSON.parse(kept) as FieldInput;
    },
  );

  async function reload() {
    const list = await attempt(() => api.listCustomFields());
    if (list) app.fields = list;
  }

  async function save() {
    const saved = await attempt(() => api.saveCustomField(field?.id ?? null, draft));
    if (!saved) return;
    await reload();
    if (isNew) draft = { ...blank };
    toast(isNew ? `Added the field “${saved.name}”` : 'Saved');
  }

  async function remove() {
    if (!field) return;
    const f = field;
    const ok = await attempt(async () => {
      await api.deleteCustomField(f.id);
      return true;
    });
    if (!ok) return;
    await reload();
    toast(`Removed the field “${f.name}”`);
  }
</script>

<form
  class="paper cz-card editor"
  class:new={isNew}
  onsubmit={(e) => {
    e.preventDefault();
    void save();
  }}
>
  {#if isNew}
    <h3>Add a field</h3>
  {:else if field}
    <h3>{field.name} <span class="lbl kind">{KIND_LABEL[field.kind]} · on {APPLIES_LABEL[field.appliesTo]}</span></h3>
  {/if}
  <div class="cols">
    <label class="field">
      <span class="lbl">Name</span>
      <input class="text-in" bind:value={draft.name} placeholder="e.g. Jira, Site, Size" />
    </label>
    <label class="field">
      <span class="lbl">Type</span>
      <select class="text-in" bind:value={draft.kind} onchange={kindChanged}>
        <option value="text">Text</option>
        <option value="number">Number</option>
        <option value="choice">Choice from a list</option>
        <option value="link">Link (e.g. Jira)</option>
      </select>
    </label>
    <label class="field">
      <span class="lbl">Shows on</span>
      <select class="text-in" bind:value={draft.appliesTo}>
        {#each places as a (a)}<option value={a}>{PLACE_LABEL[a]}</option>{/each}
      </select>
    </label>
  </div>

  {#if nowhere}
    <p class="note">This field can't be filled in on {APPLIES_LABEL[draft.appliesTo]}. Pick Entries to use it in an entry's details.</p>
  {/if}

  {#if draft.kind === 'choice'}
    <label class="field">
      <span class="lbl">Choices · one per line</span>
      <textarea class="text-in" rows="3" bind:value={draft.options} placeholder={'Small\nMedium\nLarge'}></textarea>
    </label>
  {/if}

  {#if draft.kind === 'link'}
    <div class="cols two">
      <label class="field">
        <span class="lbl">Link · {'{ticket}'} is replaced by the ticket number</span>
        <input class="text-in mono" bind:value={draft.linkTemplate} placeholder={'https://example.atlassian.net/browse/{ticket}'} spellcheck="false" />
      </label>
      <label class="field">
        <span class="lbl">Ticket prefix</span>
        <input class="text-in mono" bind:value={draft.ticketPrefix} placeholder="PROJ-" spellcheck="false" />
      </label>
    </div>
    <p class="note">
      Tickets that start with the prefix get an ↗ that opens this link in your browser, and a “Copy
      link” option. For a vendor whose tickets you can't link to one by one, leave {'{ticket}'} out
      and put their portal's address. Shiftbook itself never goes online: it only hands the address
      to your browser when you click.
      {#if sample}<br /><span class="lbl">Example</span> <span class="mono">{sample}</span>{/if}
      {#if portal}<br /><span class="lbl">Every {draft.ticketPrefix || 'matching'} ticket opens</span> <span class="mono">{draft.linkTemplate.trim()}</span>{/if}
    </p>
  {/if}

  <div class="foot">
    {#if !isNew}
      <label class="check-row"><input type="checkbox" bind:checked={draft.hidden} /> Hidden</label>
      <button class="btn danger" type="button" onclick={remove}><Icon name="trash" size={14} /> Remove</button>
    {/if}
    <button class="btn primary" type="submit" disabled={!draft.name.trim() || (!isNew && !dirty)}>
      <Icon name={isNew ? 'plus' : 'check'} size={14} />{isNew ? 'Add field' : 'Save'}
    </button>
  </div>
</form>

<style>
  .kind {
    margin-left: 8px;
    font-family: var(--ui);
  }

  .editor.new {
    border-top: 3px solid var(--accent);
  }

  .cols {
    display: grid;
    grid-template-columns: 1.4fr 1fr 1fr;
    gap: 10px;
  }

  .cols.two {
    grid-template-columns: 2fr 1fr;
  }

  .note {
    margin: 0;
    font-size: 12.5px;
    color: var(--mut);
  }

  .foot {
    display: flex;
    gap: 10px;
    justify-content: flex-end;
    align-items: center;
  }

  textarea {
    resize: vertical;
  }

  @media (max-width: 760px) {
    .cols,
    .cols.two {
      grid-template-columns: 1fr;
    }
  }
</style>
