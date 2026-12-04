<script lang="ts">
  import { invoke, isTauri } from '@tauri-apps/api/core';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import { onMount } from 'svelte';
  import SearchPanel from './SearchPanel.svelte';
  import './app.css';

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

<header class="toolbar">
  <div class="toolbar-inner">
    <div class="brand">
      <span class="brand-icon"><HardDrive size={21} aria-hidden="true" /></span>
      <h1>Tag Drive</h1>
    </div>
    {#if directory}
      <div class="archive">
        <p class="archive-path">{directory.path}</p>
        <p class="scan">
          {directory.scan.files.toLocaleString()}
          {directory.scan.files === 1 ? 'file' : 'files'} ·
          {directory.scan.folders.toLocaleString()}
          {directory.scan.folders === 1 ? 'folder' : 'folders'}
          {#if directory.scan.unreadable}
            · {directory.scan.unreadable.toLocaleString()} unreadable
            {directory.scan.unreadable === 1 ? 'path' : 'paths'}
          {/if}
        </p>
      </div>
    {/if}
    <button
      class="btn app-button {directory ? '' : 'primary'}"
      disabled={!desktop || busy}
      onclick={() => openDirectory()}
    >
      <FolderOpen size={18} aria-hidden="true" /> Open directory
    </button>
  </div>
</header>

<main class="workspace-shell">
  {#if !desktop}
    <section class="panel welcome" aria-labelledby="welcome-title">
      <h2 id="welcome-title">Open an archive</h2>
      <p>Use the Windows app to tag files and mount searches in Explorer.</p>
      <p class="muted">
        Desktop preview command <code>npm run tauri dev</code>
      </p>
    </section>
  {:else if directory}
    <div class="workspace">
      {#key directory}
        <SearchPanel disabled={busy} />
      {/key}
      <section class="panel" aria-labelledby="tags-heading">
        <h2 id="tags-heading">Selected item</h2>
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
        {#if selected}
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
            <button type="submit" disabled={busy || !name.trim()}>
              Add tag
            </button>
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
        {:else}
          <p class="muted">Select a file or folder to manage its tags.</p>
        {/if}
      </section>
    </div>
  {:else}
    <section class="panel welcome" aria-labelledby="welcome-title">
      <span class="welcome-icon">
        <FolderOpen size={26} aria-hidden="true" />
      </span>
      <h2 id="welcome-title">Open an archive</h2>
      <p>Choose a directory to tag files and mount searches in Explorer.</p>
    </section>
  {/if}

  <p role="status">{busy ? 'Working…' : message}</p>
  {#if issue}<p role="alert">{issue}</p>{/if}
</main>

<style>
  .toolbar {
    background: var(--app-surface);
    border-bottom: 1px solid var(--app-border);
  }

  .toolbar-inner {
    max-width: 80rem;
    margin-inline: auto;
    padding: 0.875rem clamp(1rem, 3vw, 2rem);
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem 1.25rem;
  }

  .brand {
    display: flex;
    gap: 0.625rem;
    align-items: center;
  }

  .brand-icon,
  .welcome-icon {
    display: grid;
    place-items: center;
    width: 2.5rem;
    height: 2.5rem;
    border-radius: var(--app-radius);
    background: var(--app-tint);
    color: var(--app-accent);
  }

  h1 {
    font-size: 1.125rem;
    font-weight: 700;
    letter-spacing: -0.015em;
  }

  .archive {
    flex: 1 1 15rem;
    min-width: 0;
    border-inline-start: 1px solid var(--app-border);
    padding-inline-start: 1.25rem;
  }

  .archive-path {
    overflow-wrap: anywhere;
    font-weight: 600;
  }

  .scan {
    color: var(--app-muted);
    font-size: 0.875rem;
  }

  .welcome {
    max-width: 39rem;
    padding: clamp(1.25rem, 4vw, 2rem);
    display: grid;
    gap: 0.75rem;
  }

  @media (max-width: 35rem) {
    .archive {
      order: 1;
      flex-basis: 100%;
      border-inline-start: 0;
      padding-inline-start: 0;
    }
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
