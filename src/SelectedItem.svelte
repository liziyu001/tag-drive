<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import File from '@lucide/svelte/icons/file';
  import Folder from '@lucide/svelte/icons/folder';
  import Fingerprint from '@lucide/svelte/icons/fingerprint';
  import Plus from '@lucide/svelte/icons/plus';
  import X from '@lucide/svelte/icons/x';
  import { tick } from 'svelte';
  import ArchivePathBar from './ArchivePathBar.svelte';
  import ArchiveTree from './ArchiveTree.svelte';
  import { protectComposition } from './input';

  type Item = {
    path: string;
    folder: boolean;
    tags: string[];
    ancestors: string[];
  };
  type Selection = { kind: 'file' | 'folder' } | { kind: 'path'; path: string };

  let {
    disabled,
    onCatalogChange,
    root,
    scopeId,
    busy = $bindable(false),
  }: {
    disabled: boolean;
    onCatalogChange: () => void;
    root: string;
    scopeId: number;
    busy?: boolean;
  } = $props();
  let selected = $state<Item | null>(null);
  let batchTags = $state.raw<string[]>([]);
  let selectedPaths = $state.raw<string[]>([]);
  let previewPaths = $state.raw<string[] | null>(null);
  let queuedPaths: string[] | null = null;
  let pathDraft = $state('');
  let pathIssue = $state('');
  let tree = $state<ArchiveTree>();
  let requestId = 0;
  let name = $state('');
  let message = $state('');
  let issue = $state('');
  let tagInput = $state<HTMLInputElement>();
  const unavailable = $derived(disabled || busy);
  const treeDisabled = $derived(disabled || (busy && previewPaths === null));
  const tags = $derived(selected?.tags ?? batchTags);
  const selectedName = $derived(
    selected?.path.split(/[\\/]/).filter(Boolean).at(-1),
  );

  async function perform(operation: () => Promise<void>) {
    if (unavailable) return;
    busy = true;
    message = '';
    issue = '';
    try {
      await operation();
    } catch (error) {
      issue = String(error);
    } finally {
      busy = false;
    }
  }

  async function pick(selection: Selection, reveal: boolean) {
    if (unavailable) return;
    tree?.cancelReveal();
    busy = true;
    pathIssue = '';
    try {
      const item = await invoke<Item | null>('pick_item', {
        scopeId,
        requestId: ++requestId,
        selection,
      });
      if (!item) return;
      selected = item;
      batchTags = [];
      selectedPaths = [item.path];
      pathDraft = item.path;
      name = '';
      message = '';
      issue = '';
      onCatalogChange();
      if (reveal) void tree?.reveal(item.path, item.ancestors);
    } catch (error) {
      pathIssue = String(error);
    } finally {
      busy = false;
    }
  }

  async function selectRows(paths: string[]) {
    if (treeDisabled) return;
    queuedPaths = paths;
    const selectingRows = previewPaths !== null;
    previewPaths = paths;
    if (selectingRows) return;
    // Keep row clicks responsive while Rust validates the preceding selection.
    while (queuedPaths !== null) {
      const next = queuedPaths;
      queuedPaths = null;
      await commitRows(next);
    }
    previewPaths = null;
  }

  async function commitRows(paths: string[]) {
    if (unavailable) return;
    if (paths.length === 1) {
      await pick({ kind: 'path', path: paths[0] }, false);
      return;
    }
    tree?.cancelReveal();
    pathIssue = '';
    await perform(async () => {
      batchTags = await invoke<string[]>('pick_archive_batch', {
        scopeId,
        requestId: ++requestId,
        paths,
      });
      selected = null;
      selectedPaths = paths;
      pathDraft = '';
      name = '';
    });
  }

  async function editTag(tag: string, add: boolean) {
    await perform(async () => {
      if (selected) {
        selected = await invoke<Item>('edit_tag', { name: tag, add });
        message = add ? 'Tag added.' : 'Tag removed.';
      } else {
        batchTags = await invoke<string[]>('edit_archive_batch_tag', {
          name: tag,
          add,
        });
        const count = selectedPaths.length.toLocaleString();
        message = add
          ? `Tag applied to ${count} items.`
          : 'Tag removed from the selection.';
      }
      onCatalogChange();
      if (add) name = '';
    });
    await tick();
    tagInput?.focus();
  }

  async function applyRecursively() {
    await perform(async () => {
      const result = await invoke<{ selected: Item; count: number }>(
        'recursive_apply',
        { name },
      );
      selected = result.selected;
      onCatalogChange();
      name = '';
      message = `Tagged ${result.count.toLocaleString()} ${result.count === 1 ? 'item' : 'items'}.`;
    });
    await tick();
    tagInput?.focus();
  }

  function saveFingerprint() {
    return perform(async () => {
      await invoke('save_recovery_fingerprint');
      message = 'Recovery fingerprint saved.';
    });
  }
</script>

<section class="panel item-panel" aria-labelledby="tags-heading">
  <h2 id="tags-heading">
    {selectedPaths.length > 1 ? 'Selected items' : 'Selected item'}
  </h2>
  <ArchivePathBar
    bind:value={pathDraft}
    issue={pathIssue}
    disabled={unavailable}
    onPath={(path) => pick({ kind: 'path', path }, true)}
    onBrowse={(kind) => pick({ kind }, true)}
  />
  <ArchiveTree
    bind:this={tree}
    {root}
    {scopeId}
    selectedPaths={previewPaths ?? selectedPaths}
    disabled={treeDisabled}
    onSelect={selectRows}
  />

  {#if selected}
    <div class="item-summary">
      <div class="item-kind">
        {#if selected.folder}<Folder size={17} aria-hidden="true" />{:else}<File
            size={17}
            aria-hidden="true"
          />{/if}
        {selected.folder ? 'Folder' : 'File'}
      </div>
      <h3>{selectedName ?? selected.path}</h3>
      <p class="path muted">{selected.path}</p>
    </div>
  {:else if selectedPaths.length > 1}
    <p aria-live="polite">
      {selectedPaths.length.toLocaleString()} items selected
    </p>
  {/if}

  {#if selectedPaths.length}
    {#if tags.length}
      <ul class="chips" aria-label="Assigned tags" role="list">
        {#each tags as tag (tag)}
          <li class="chip">
            <span>{tag}</span>
            <button
              type="button"
              class="chip-remove"
              disabled={unavailable}
              aria-label={`Remove ${tag}`}
              onclick={() => editTag(tag, false)}
            >
              <X size={16} aria-hidden="true" />
            </button>
          </li>
        {/each}
      </ul>
    {:else}
      <p class="muted">No tags assigned.</p>
    {/if}
    <form
      onsubmit={(event) => {
        event.preventDefault();
        if (name.trim()) void editTag(name, true);
      }}
    >
      <label for="tag-name">Tag name</label>
      <div class="field-row">
        <input
          id="tag-name"
          class="app-input"
          bind:this={tagInput}
          bind:value={name}
          disabled={unavailable}
          onkeydown={protectComposition}
        />
        <button
          type="submit"
          class="btn app-button primary"
          disabled={unavailable || !name.trim()}
        >
          <Plus size={17} aria-hidden="true" /> Add tag
        </button>
      </div>
    </form>
    {#if selected?.folder}
      <div>
        <button
          type="button"
          class="btn app-button"
          disabled={unavailable || !name.trim()}
          onclick={applyRecursively}
        >
          Recursive apply
        </button>
      </div>
    {:else if selected}
      <div>
        <button
          type="button"
          class="btn app-button"
          disabled={unavailable}
          onclick={saveFingerprint}
        >
          <Fingerprint size={18} aria-hidden="true" /> Save recovery fingerprint
        </button>
      </div>
    {/if}
  {:else}
    <p class="muted">Select a file or folder to manage its tags.</p>
  {/if}

  <p class="feedback" role="status">{busy ? 'Working…' : message}</p>
  {#if issue}<p class="notice error" role="alert">{issue}</p>{/if}
</section>

<style>
  .item-panel {
    grid-area: item;
    display: grid;
    gap: 1rem;
  }

  .item-summary {
    min-width: 0;
    padding: 0.875rem;
    border: 1px solid var(--app-border);
    border-radius: var(--app-radius);
    background: var(--app-muted-surface);
    overflow-wrap: anywhere;
  }

  .item-kind {
    display: flex;
    align-items: center;
    gap: 0.375rem;
    margin-bottom: 0.25rem;
    color: var(--app-muted);
    font-size: 0.875rem;
  }

  h3 {
    font-weight: 700;
  }

  .path {
    font-size: 0.875rem;
  }

  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }

  .chip {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    max-width: 100%;
    padding-inline-start: 0.75rem;
    border: 1px solid var(--app-border);
    border-radius: var(--app-radius);
    background: var(--app-tint);
    overflow-wrap: anywhere;
  }

  .chip-remove {
    display: grid;
    flex: none;
    place-items: center;
    width: 2rem;
    min-height: 2rem;
    border-radius: var(--app-radius);
    color: var(--app-accent);
  }

  .chip-remove:hover:not(:disabled) {
    background: var(--app-muted-surface);
  }
</style>
