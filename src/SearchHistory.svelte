<script module lang="ts">
  export type HistoryEntry = { id: number; expression: string };
</script>

<script lang="ts">
  import Ellipsis from '@lucide/svelte/icons/ellipsis';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import Pencil from '@lucide/svelte/icons/pencil';
  import Play from '@lucide/svelte/icons/play';
  import Trash2 from '@lucide/svelte/icons/trash-2';
  import { Menu, Portal } from '@skeletonlabs/skeleton-svelte';

  let {
    entries,
    disabled,
    loading,
    onRun,
    onMountSearch,
    mountUnavailable,
    onEdit,
    onDelete,
  }: {
    entries: HistoryEntry[];
    disabled: boolean;
    loading: boolean;
    onRun: (entry: HistoryEntry) => void;
    onMountSearch: (entry: HistoryEntry) => void;
    mountUnavailable: boolean;
    onEdit: (entry: HistoryEntry) => void;
    onDelete: (entry: HistoryEntry) => void;
  } = $props();
</script>

<section class="panel history-panel" aria-labelledby="history-heading">
  <h2 id="history-heading">Search history</h2>
  {#if loading}
    <p class="muted" role="status">Loading search history…</p>
  {:else if entries.length}
    <ul id="search-history" aria-labelledby="history-heading" role="list">
      {#each entries as entry (entry.id)}
        {@const query = entry.expression || 'All tracked items'}
        <li>
          <code>{query}</code>
          <div class="action-row">
            <button
              type="button"
              class="btn app-button ghost"
              {disabled}
              aria-label={`Run ${query}`}
              data-history-action="run"
              onclick={() => onRun(entry)}
            >
              <Play size={16} aria-hidden="true" /> Run
            </button>
            <button
              type="button"
              class="btn app-button"
              disabled={disabled || mountUnavailable}
              aria-label={`Mount ${query}`}
              onclick={() => onMountSearch(entry)}
            >
              <HardDrive size={17} aria-hidden="true" /> Mount
            </button>
            <Menu
              positioning={{ placement: 'bottom-end' }}
              onSelect={({ value }) => {
                if (disabled) return;
                if (value === 'edit') onEdit(entry);
                if (value === 'delete') onDelete(entry);
              }}
            >
              <Menu.Trigger
                class="btn app-button ghost icon-button"
                {disabled}
                aria-label={`Actions for ${query}`}
              >
                <Ellipsis size={20} aria-hidden="true" />
              </Menu.Trigger>
              <Portal>
                <Menu.Positioner class="history-menu-positioner">
                  <Menu.Content
                    class="history-menu"
                    aria-label={`Actions for ${query}`}
                  >
                    <Menu.Item
                      value="edit"
                      class="history-menu-item"
                      aria-label={`Edit ${query}`}
                    >
                      <Pencil size={16} aria-hidden="true" />
                      <Menu.ItemText>Edit</Menu.ItemText>
                    </Menu.Item>
                    <Menu.Item
                      value="delete"
                      class="history-menu-item delete"
                      aria-label={`Delete ${query}`}
                    >
                      <Trash2 size={16} aria-hidden="true" />
                      <Menu.ItemText>Delete</Menu.ItemText>
                    </Menu.Item>
                  </Menu.Content>
                </Menu.Positioner>
              </Portal>
            </Menu>
          </div>
        </li>
      {/each}
    </ul>
  {:else}
    <p class="muted">Successful searches appear here.</p>
  {/if}
</section>

<style>
  .history-panel {
    grid-area: history;
  }

  h2 {
    margin-bottom: 0.75rem;
  }

  li {
    display: flex;
    align-items: center;
    gap: 0.375rem 0.75rem;
    flex-wrap: wrap;
    min-height: 3rem;
    padding-block: 0.25rem;
    border-top: 1px solid var(--app-border);
  }

  code {
    flex: 1 1 10rem;
    min-width: 0;
    padding: 0;
    background: transparent;
    color: var(--app-text);
    font: 0.9375rem / 1.5 var(--app-mono);
    overflow-wrap: anywhere;
  }
</style>
