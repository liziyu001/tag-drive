<script lang="ts">
  import Search from '@lucide/svelte/icons/search';
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick, type Snippet } from 'svelte';
  import QueryInput from './QueryInput.svelte';
  import { createQueryDraft } from './queryDraft.svelte';
  import type { ScopedTags, TagGroup } from './scopedTags.svelte';
  import SearchHistory, { type HistoryEntry } from './SearchHistory.svelte';
  import TagFilter from './TagFilter.svelte';

  let {
    disabled,
    itemPanel,
    mountUnavailable,
    onMountSearch,
    scopedTags,
    onCatalogChange,
    busy = $bindable(false),
  }: {
    disabled: boolean;
    itemPanel: Snippet;
    mountUnavailable: boolean;
    onMountSearch: (expression: string) => void;
    scopedTags: ScopedTags;
    onCatalogChange: () => void;
    busy?: boolean;
  } = $props();
  const draft = createQueryDraft();
  type SearchTotals = { files: number; folders: number };
  let totals = $state<SearchTotals | null>(null);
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
    if (draft.state.status === 'formatting' || draft.state.composing) return;
    return perform(async () => {
      totals = null;
      try {
        totals = await invoke<SearchTotals>('run_search', {
          expression: draft.state.text,
          editId,
        });
      } finally {
        onCatalogChange();
      }
      editId = null;
      await refreshHistory();
    });
  }

  function runPast(entry: HistoryEntry) {
    void draft.setText(entry.expression);
    editId = null;
    void runSearch();
  }

  function beginEdit(entry: HistoryEntry) {
    void draft.setText(entry.expression);
    editId = entry.id;
    totals = null;
    issue = '';
    // Let the history menu finish returning focus before entering the query.
    requestAnimationFrame(() => queryInput?.focus());
  }

  async function cancelEdit() {
    void draft.setText('');
    editId = null;
    totals = null;
    issue = '';
    await tick();
    queryInput?.focus();
  }

  function editText(expression: string) {
    totals = null;
    issue = '';
    void draft.setText(expression);
  }

  async function editGroup(group: TagGroup, name: string, add: boolean) {
    if (disabled || busy || loading) return;
    if (await draft.changeGroup(group, name, add)) {
      totals = null;
      issue = '';
    }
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
    return draft.invalidate;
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
        <QueryInput
          bind:input={queryInput}
          text={draft.state.text}
          tags={scopedTags}
          composing={draft.state.composing}
          onText={editText}
          onCompositionStart={draft.startComposition}
          onCompositionEnd={draft.endComposition}
          disabled={disabled || busy || loading}
        />
        <button
          type="submit"
          class="btn app-button primary"
          disabled={disabled ||
            busy ||
            loading ||
            draft.state.status === 'formatting'}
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
      {#if busy}Working…{:else if totals && !totals.files && !totals.folders}No
        matches.{:else if totals}{totals.files.toLocaleString()}
        {totals.files === 1 ? 'file' : 'files'} and {totals.folders.toLocaleString()}
        {totals.folders === 1 ? 'folder' : 'folders'} matched.{/if}
    </p>
    {#if issue}<p class="notice error" role="alert">{issue}</p>{/if}
    <details class="query-builder">
      <summary>Build query</summary>
      {#if draft.state.status === 'invalid'}
        <p class="notice">
          Finish or correct the query to edit it with the picker. The groups
          show the last valid query.
        </p>
      {/if}
      <TagFilter
        groups={draft.state.groups}
        {...scopedTags}
        disabled={disabled ||
          busy ||
          loading ||
          draft.state.status !== 'ready' ||
          draft.state.composing}
        onChange={editGroup}
        onRetry={onCatalogChange}
      />
      {#if draft.state.issue}<p class="notice error" role="alert">
          {draft.state.issue}
        </p>{/if}
    </details>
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

  .query-builder {
    padding-top: 0.75rem;
    border-top: 1px solid var(--app-border);
  }

  .query-builder[open] summary {
    margin-bottom: 0.75rem;
  }

  code {
    font-family: var(--app-mono);
  }

  .edit-note {
    background: var(--app-muted-surface);
  }
</style>
