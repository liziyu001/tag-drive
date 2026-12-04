<script lang="ts">
  import Search from '@lucide/svelte/icons/search';
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick, type Snippet } from 'svelte';
  import { protectComposition } from './input';
  import SearchHistory, { type HistoryEntry } from './SearchHistory.svelte';

  let {
    disabled,
    itemPanel,
    busy = $bindable(false),
  }: { disabled: boolean; itemPanel: Snippet; busy?: boolean } = $props();
  let expression = $state('');
  let count = $state<number | null>(null);
  let issue = $state('');
  let history = $state<HistoryEntry[]>([]);
  let loading = $state(true);
  type MountInfo = { root: string; directory: string; expression: string };
  let mounted = $state<MountInfo | null>(null);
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

  function mountPast(entry: HistoryEntry) {
    return perform(async () => {
      mounted = await invoke<MountInfo>('start_mount', {
        expression: entry.expression,
      });
    });
  }

  function openExplorer() {
    return perform(async () => {
      await invoke('open_mount');
    });
  }

  function unmount() {
    return perform(async () => {
      await invoke('unmount_search');
      mounted = null;
    });
  }

  onMount(() => {
    void (async () => {
      try {
        await refreshHistory();
        mounted = await invoke<MountInfo | null>('get_mount_info');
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
      <h2 id="search-heading">Search tags</h2>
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
    {#if mounted}
      <div class="notice mount" aria-label="Mounted search">
        <p>
          <strong>{mounted.root}</strong>
          <code>{mounted.expression || 'All tracked items'}</code>
        </p>
        <p>{mounted.directory}</p>
        <div class="action-row">
          <button
            type="button"
            class="btn app-button"
            disabled={disabled || busy}
            onclick={openExplorer}
          >
            Open in Explorer
          </button>
          <button
            type="button"
            class="btn app-button"
            disabled={disabled || busy}
            onclick={unmount}
          >
            Unmount
          </button>
        </div>
      </div>
    {/if}
  </section>
  {@render itemPanel()}
  <SearchHistory
    entries={history}
    disabled={disabled || busy || loading}
    {loading}
    onRun={runPast}
    onMountSearch={mountPast}
    mounted={mounted !== null}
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
