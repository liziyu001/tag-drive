<script lang="ts">
  import X from '@lucide/svelte/icons/x';
  import { tick } from 'svelte';
  import { protectComposition } from './input';
  import type { QueryGroups, ScopedTag, TagGroup } from './scopedTags.svelte';

  let {
    groups,
    entries,
    loading,
    issue,
    disabled = false,
    onChange,
    onRetry,
  }: {
    groups: QueryGroups;
    entries: ScopedTag[];
    loading: boolean;
    issue: string;
    disabled?: boolean;
    onChange: (
      group: TagGroup,
      name: string,
      add: boolean,
    ) => void | Promise<void>;
    onRetry: () => void;
  } = $props();

  const operators = [
    { id: 'all', label: 'Require all', symbol: '+' },
    { id: 'any', label: 'Match any', symbol: '|' },
    { id: 'none', label: 'Exclude', symbol: '−' },
  ] as const;
  let operator = $state<TagGroup>('all');
  let filter = $state('');
  let filterInput = $state<HTMLInputElement>();
  let groupPicker = $state<HTMLFieldSetElement>();
  const matches = $derived(
    entries.filter(({ name }) =>
      name.toLowerCase().includes(filter.trim().toLowerCase()),
    ),
  );

  async function change(
    group: TagGroup,
    name: string,
    add: boolean,
    button: HTMLButtonElement,
  ) {
    await onChange(group, name, add);
    await tick();
    if (
      document.activeElement === button ||
      document.activeElement === document.body
    ) {
      const target =
        filterInput ??
        groupPicker?.querySelector<HTMLInputElement>('input:checked');
      target?.focus({ preventScroll: true });
    }
  }
</script>

<div class="tag-filter">
  {#each operators as { id, label } (id)}
    {#if groups[id].length}
      <div class="selected-group">
        <span>{label}</span>
        <ul role="list" aria-label={label}>
          {#each new Set(groups[id]) as name (name)}
            <li>
              <span>{name}</span>
              <button
                type="button"
                {disabled}
                aria-label={`Remove ${name} from ${label}`}
                onclick={(event) =>
                  change(id, name, false, event.currentTarget)}
              >
                <X size={16} aria-hidden="true" />
              </button>
            </li>
          {/each}
        </ul>
      </div>
    {/if}
  {/each}

  <fieldset class="operators" bind:this={groupPicker} {disabled}>
    <legend>Add tags to</legend>
    <div class="action-row">
      {#each operators as { id, label, symbol } (id)}
        <label class:active={operator === id}>
          <input
            type="radio"
            name="tag-group"
            value={id}
            bind:group={operator}
          />
          <code aria-hidden="true">{symbol}</code>
          {label}
        </label>
      {/each}
    </div>
  </fieldset>

  {#if loading}
    <p class="muted" role="status">Loading tags…</p>
  {:else if issue}
    <div class="action-row">
      <p class="notice error" role="alert">{issue}</p>
      <button type="button" class="btn app-button" onclick={onRetry}>
        Retry tags
      </button>
    </div>
  {:else if entries.length === 0}
    <p class="muted">No searchable tags in this directory.</p>
  {:else}
    <label for="filter-tags">Find a tag</label>
    <input
      id="filter-tags"
      type="search"
      class="app-input"
      bind:this={filterInput}
      bind:value={filter}
      onkeydown={protectComposition}
      {disabled}
    />
    {#if matches.length === 0}
      <p class="muted" role="status">No tags match that name.</p>
    {:else}
      <ul class="available" role="list" aria-label="Tags in this directory">
        {#each matches as { name, count } (name)}
          <li>
            <button
              type="button"
              class="btn app-button ghost"
              disabled={disabled || groups[operator].includes(name)}
              onclick={(event) =>
                change(operator, name, true, event.currentTarget)}
            >
              <span>{name}</span>
              <span
                class="muted"
                title={`${count.toLocaleString()} items in the opened directory`}
              >
                {count.toLocaleString()}
              </span>
            </button>
          </li>
        {/each}
      </ul>
    {/if}
  {/if}
</div>

<style>
  .tag-filter {
    display: grid;
    gap: 0.5rem;
  }

  legend,
  .selected-group > span {
    font-weight: 600;
    margin-bottom: 0.25rem;
  }

  .operators label {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.375rem;
    min-height: var(--app-control);
    padding: 0.5rem 0.625rem;
    border: 1px solid var(--app-input-border);
    border-radius: var(--app-radius);
  }

  .operators label.active,
  .selected-group li {
    background: var(--app-tint);
  }

  .selected-group ul {
    display: flex;
    flex-wrap: wrap;
    gap: 0.375rem;
  }

  .selected-group li {
    display: flex;
    align-items: center;
    gap: 0.25rem;
    padding-inline-start: 0.625rem;
    border: 1px solid var(--app-border);
    border-radius: var(--app-radius);
    overflow-wrap: anywhere;
  }

  .selected-group button {
    display: grid;
    flex: none;
    place-items: center;
    width: 2rem;
    min-height: 2rem;
    color: var(--app-accent);
  }

  .available {
    max-height: 12rem;
    overflow: auto;
    border: 1px solid var(--app-border);
    border-radius: var(--app-radius);
    padding: 0.25rem;
  }

  .available button {
    justify-content: space-between;
    width: 100%;
    text-align: start;
    overflow-wrap: anywhere;
  }
</style>
