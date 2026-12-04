<script lang="ts">
  import Search from '@lucide/svelte/icons/search';
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick, type Snippet } from 'svelte';
  import { protectComposition } from './input';
  import SearchHistory, { type HistoryEntry } from './SearchHistory.svelte';
  import TagFilterPreview from './TagFilterPreview.svelte';

  let {
    disabled,
    itemPanel,
    mountUnavailable,
    onMountSearch,
    busy = $bindable(false),
  }: {
    disabled: boolean;
    itemPanel: Snippet;
    mountUnavailable: boolean;
    onMountSearch: (expression: string) => void;
    busy?: boolean;
  } = $props();
  let expression = $state('');
  let count = $state<number | null>(null);
  let issue = $state('');
  let history = $state<HistoryEntry[]>([]);
  let loading = $state(true);
  let editId = $state<number | null>(null);
  let queryInput = $state<HTMLInputElement>();

  async function perform(operation: () => Promise<void>) {
    if (busy || disabled) return;
    busy = true;
    issue = '';
    try {
      await operation();
    } catch (error) {
      issue = String(error);
    } finally {
      busy = false;
    }
  }

  async function refreshHistory() {
    history = await invoke<HistoryEntry[]>('get_search_history');
  }

  function runSearch() {
    return perform(async () => {
      count = null;
      count = await invoke<number>('run_search', { expression, editId });
      editId = null;
      await refreshHistory();
    });
  }

  function runPast(entry: HistoryEntry) {
    expression = entry.expression;
    editId = null;
    void runSearch();
  }

  function beginEdit(entry: HistoryEntry) {
    expression = entry.expression;
    editId = entry.id;
    count = null;
    issue = '';
    // Let the history menu finish returning focus before entering the query.
    requestAnimationFrame(() => queryInput?.focus());
  }

  async function cancelEdit() {
    expression = '';
    editId = null;
    count = null;
    issue = '';
    await tick();
    queryInput?.focus();
  }

  async function deletePast(entry: HistoryEntry) {
    await perform(async () => {
      await invoke('remove_search', { id: entry.id });
      if (editId === entry.id) await cancelEdit();
      await refreshHistory();
    });
    await tick();
    queryInput?.focus();
  }

  onMount(() => {
    void (async () => {
      try {
        await refreshHistory();
      } catch (error) {
        issue = String(error);
      } finally {
        loading = false;
      }
    })();
  });
</script>

<div class="workspace">
  <section
    id="tag-search"
    class="panel search-panel"
    aria-labelledby="search-heading"
  >
    <div class="search-heading">
      <h2 id="search-heading" tabindex="-1">Search tags</h2>
      <details>
        <summary>Query help</summary>
        <p>
          Require <code>+film</code>, exclude <code>-duplicate</code>, or match
          any of
          <code>|rare |remastered</code>. Quote a tag like
          <code>+"director's cut"</code>. Leave the query blank to find all
          tracked items.
        </p>
      </details>
    </div>
    <form
      onsubmit={(event) => {
        event.preventDefault();
        void runSearch();
      }}
    >
      <label class="sr-only" for="tag-query">Tag query</label>
      <div class="field-row">
        <input
          id="tag-query"
          class="app-input query"
          placeholder="+film -duplicate"
          bind:this={queryInput}
          bind:value={expression}
          onkeydown={protectComposition}
          oninput={() => {
            count = null;
            issue = '';
          }}
          disabled={disabled || busy || loading}
        />
        <button
          type="submit"
          class="btn app-button primary"
          disabled={disabled || busy || loading}
        >
          <Search size={18} aria-hidden="true" /> Search
        </button>
        {#if editId !== null}
          <button
            type="button"
            class="btn app-button ghost"
            disabled={disabled || busy}
            onclick={cancelEdit}
          >
            Cancel edit
          </button>
        {/if}
      </div>
    </form>
    {#if editId !== null}<p class="notice edit-note">
        Editing a past search. Search to save the change.
      </p>{/if}
    <p class="feedback" role="status">
      {#if busy}Working…{:else if count === 0}No matching tracked items.{:else if count !== null}{count.toLocaleString()}
        {count === 1 ? 'match' : 'matches'}.{/if}
    </p>
    {#if issue}<p class="notice error" role="alert">{issue}</p>{/if}
    {#if import.meta.env.DEV || import.meta.env.VITE_TAG_FILTER_PREVIEW === '1'}
      <TagFilterPreview />
    {/if}
  </section>
  {@render itemPanel()}
  <SearchHistory
    entries={history}
    disabled={disabled || busy || loading}
    {loading}
    onRun={runPast}
    onMountSearch={(entry) => onMountSearch(entry.expression)}
    {mountUnavailable}
    onEdit={beginEdit}
    onDelete={deletePast}
  />
</div>

<style>
  .search-panel {
    grid-area: query;
    display: grid;
    gap: 0.75rem;
  }

  .search-heading {
    display: grid;
    grid-template-columns: 1fr auto;
    align-items: start;
    gap: 0.5rem;
  }

  .search-heading:has(details[open]) {
    grid-template-columns: 1fr;
  }

  summary {
    width: fit-content;
    color: var(--app-accent);
    cursor: pointer;
    padding-block: 0.125rem;
  }

  details p {
    margin-top: 0.5rem;
    color: var(--app-muted);
  }

  code,
  .query {
    font-family: var(--app-mono);
  }

  .edit-note {
    background: var(--app-muted-surface);
  }
</style>
