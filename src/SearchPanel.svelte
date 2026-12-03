<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import SearchHistory, { type HistoryEntry } from './SearchHistory.svelte';

  let { disabled }: { disabled: boolean } = $props();
  let expression = $state('');
  let count = $state<number | null>(null);
  let busy = $state(false);
  let issue = $state('');
  let history = $state<HistoryEntry[]>([]);
  let editId = $state<number | null>(null);
  let queryInput: HTMLInputElement;

  async function perform(operation: () => Promise<void>) {
    if (busy) return;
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
    queryInput.focus();
  }

  function cancelEdit() {
    expression = '';
    editId = null;
    count = null;
    issue = '';
  }

  function deletePast(entry: HistoryEntry) {
    return perform(async () => {
      await invoke('remove_search', { id: entry.id });
      if (editId === entry.id) cancelEdit();
      await refreshHistory();
    });
  }

  onMount(() => {
    void perform(refreshHistory);
  });
</script>

<section id="tag-search" aria-labelledby="search-heading">
  <h2 id="search-heading">Search tags</h2>
  <form
    onsubmit={(event) => {
      event.preventDefault();
      void runSearch();
    }}
  >
    <label for="tag-query">Tag query</label>
    <input
      id="tag-query"
      aria-describedby="query-hint"
      bind:this={queryInput}
      bind:value={expression}
      oninput={() => {
        count = null;
        issue = '';
      }}
      disabled={disabled || busy}
    />
    <button type="submit" disabled={disabled || busy}>Search</button>
    {#if editId !== null}
      <button type="button" disabled={disabled || busy} onclick={cancelEdit}>
        Cancel edit
      </button>
    {/if}
  </form>
  {#if editId !== null}<p>
      Editing a past search. Search to save the change.
    </p>{/if}
  <p id="query-hint">
    Require <code>+film</code>, exclude <code>-duplicate</code>, or match any of
    <code>|rare |remastered</code>. Quote a name like
    <code>+"director's cut"</code>. Leave the query blank to find all tracked
    items.
  </p>
  <p role="status">
    {#if busy}Working…{:else if count === 0}No matching tracked items.{:else if count !== null}
      {count.toLocaleString()} {count === 1 ? 'match' : 'matches'}.
    {/if}
  </p>
  {#if issue}<p role="alert">{issue}</p>{/if}
  <SearchHistory
    entries={history}
    disabled={disabled || busy}
    onRun={runPast}
    onEdit={beginEdit}
    onDelete={deletePast}
  />
</section>

<style>
  section {
    margin-block: 1.75rem;
  }
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  input {
    flex: 1 1 16rem;
    min-width: 0;
  }
  input,
  button {
    font: inherit;
    padding: 0.25rem 0.5rem;
  }
</style>
