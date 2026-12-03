<script lang="ts">
  import { invoke, isTauri } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import SearchPanel from './SearchPanel.svelte';

  type OpenDirectory = {
    path: string;
    scan: { folders: number; files: number; unreadable: number };
  };
  type SelectedItem = { path: string; folder: boolean; tags: string[] };
  type Selection = 'file' | 'folder' | 'openedDirectory';

  const desktop = isTauri();
  let directory = $state<OpenDirectory | null>(null);
  let selected = $state<SelectedItem | null>(null);
  let name = $state('');
  let busy = $state(false);
  let message = $state('');
  let issue = $state('');

  async function act(operation: () => Promise<void>) {
    if (busy) return;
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

  function openDirectory(startup = false) {
    return act(async () => {
      const opened = await invoke<OpenDirectory | null>('open_directory', {
        startup,
      });
      if (!opened) return;
      directory = opened;
      selected = null;
      name = '';
    });
  }

  function pick(selection: Selection) {
    return act(async () => {
      const item = await invoke<SelectedItem | null>('pick_item', {
        selection,
      });
      if (!item) return;
      selected = item;
      name = '';
    });
  }

  function editTag(tag: string, add: boolean) {
    return act(async () => {
      selected = await invoke<SelectedItem>('edit_tag', { name: tag, add });
      if (add) name = '';
      message = add ? 'Tag added.' : 'Tag removed.';
    });
  }

  function applyRecursively() {
    return act(async () => {
      const result = await invoke<{ selected: SelectedItem; count: number }>(
        'recursive_apply',
        {
          name,
        },
      );
      selected = result.selected;
      name = '';
      message = `Tagged ${result.count.toLocaleString()} ${result.count === 1 ? 'item' : 'items'}.`;
    });
  }

  function saveFingerprint() {
    return act(async () => {
      await invoke('save_recovery_fingerprint');
      message = 'Recovery fingerprint saved.';
    });
  }

  onMount(() => {
    if (desktop) void openDirectory(true);
  });
</script>

<main>
  <h1>Tag Drive</h1>
  <button disabled={!desktop || busy} onclick={() => openDirectory()}>
    Open directory
  </button>

  {#if !desktop}
    <p>Browser preview. Open Tag Drive with <code>npm run tauri dev</code>.</p>
  {:else if directory}
    <section aria-labelledby="directory-heading">
      <h2 id="directory-heading">Opened directory</h2>
      <p class="path">{directory.path}</p>
      <p>
        {directory.scan.files.toLocaleString()}
        {directory.scan.files === 1 ? 'file' : 'files'},
        {directory.scan.folders.toLocaleString()}
        {directory.scan.folders === 1 ? 'folder' : 'folders'}
        {#if directory.scan.unreadable}
          · {directory.scan.unreadable.toLocaleString()} unreadable paths
        {/if}
      </p>
      <div class="actions">
        <button disabled={busy} onclick={() => pick('file')}>
          Select file
        </button>
        <button disabled={busy} onclick={() => pick('folder')}>
          Select folder
        </button>
        <button disabled={busy} onclick={() => pick('openedDirectory')}>
          Select opened folder
        </button>
      </div>
    </section>
  {/if}

  {#if selected}
    <section aria-labelledby="tags-heading">
      <h2 id="tags-heading">Tags</h2>
      <p class="path">{selected.path}</p>
      {#if selected.tags.length}
        <ul aria-label="Assigned tags">
          {#each selected.tags as tag (tag)}
            <li>
              {tag}
              <button
                disabled={busy}
                aria-label={`Remove ${tag}`}
                onclick={() => editTag(tag, false)}
              >
                Remove
              </button>
            </li>
          {/each}
        </ul>
      {/if}
      <form
        onsubmit={(event) => {
          event.preventDefault();
          if (name.trim()) void editTag(name, true);
        }}
      >
        <label for="tag-name">Tag name</label>
        <input id="tag-name" bind:value={name} disabled={busy} />
        <button type="submit" disabled={busy || !name.trim()}>Add tag</button>
        {#if selected.folder}
          <button
            type="button"
            disabled={busy || !name.trim()}
            onclick={applyRecursively}
          >
            Recursive apply
          </button>
        {/if}
      </form>
      {#if !selected.folder}
        <button disabled={busy} onclick={saveFingerprint}>
          Save recovery fingerprint
        </button>
      {/if}
    </section>
  {/if}

  <p role="status">{busy ? 'Working…' : message}</p>
  {#if issue}<p role="alert">{issue}</p>{/if}
  {#if directory}
    {#key directory}
      <SearchPanel disabled={busy} />
    {/key}
  {/if}
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
  }

  main {
    max-width: 48rem;
    margin: 3rem auto;
    padding: 0 1.5rem;
  }

  section {
    margin-block: 1.75rem;
  }

  .path {
    overflow-wrap: anywhere;
  }

  .actions,
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }

  input,
  button {
    font: inherit;
    padding: 0.25rem 0.5rem;
  }

  li {
    margin-block: 0.35rem;
  }
</style>
