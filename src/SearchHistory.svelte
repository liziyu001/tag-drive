<script module lang="ts">
  export type HistoryEntry = { id: number; expression: string };
</script>

<script lang="ts">
  let {
    entries,
    disabled,
    onRun,
    onMountSearch,
    mounted,
    onEdit,
    onDelete,
  }: {
    entries: HistoryEntry[];
    disabled: boolean;
    onRun: (entry: HistoryEntry) => void;
    onMountSearch: (entry: HistoryEntry) => void;
    mounted: boolean;
    onEdit: (entry: HistoryEntry) => void;
    onDelete: (entry: HistoryEntry) => void;
  } = $props();
</script>

{#if entries.length}
  <h3 id="history-heading">Search history</h3>
  <ul id="search-history" aria-labelledby="history-heading">
    {#each entries as entry (entry.id)}
      {@const query = entry.expression || 'All tracked items'}
      <li>
        <code>{query}</code>
        <div class="actions">
          <button
            type="button"
            {disabled}
            aria-label={`Run ${query}`}
            data-history-action="run"
            onclick={() => onRun(entry)}
          >
            Run
          </button>
          <button
            type="button"
            disabled={disabled || mounted}
            aria-label={`Mount ${query}`}
            onclick={() => onMountSearch(entry)}
          >
            Mount
          </button>
          <button
            type="button"
            {disabled}
            aria-label={`Edit ${query}`}
            data-history-action="edit"
            onclick={() => onEdit(entry)}
          >
            Edit
          </button>
          <button
            type="button"
            {disabled}
            aria-label={`Delete ${query}`}
            data-history-action="delete"
            onclick={() => onDelete(entry)}
          >
            Delete
          </button>
        </div>
      </li>
    {/each}
  </ul>
{/if}

<style>
  ul {
    padding: 0;
    list-style: none;
  }
  li {
    display: flex;
    align-items: baseline;
    gap: 0.5rem 1rem;
    flex-wrap: wrap;
    margin-block: 0.65rem;
  }
  code {
    flex: 1 1 15rem;
    overflow-wrap: anywhere;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.35rem;
  }
  button {
    font: inherit;
    padding: 0.25rem 0.5rem;
  }
</style>
