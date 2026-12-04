<script lang="ts">
  import { invoke, isTauri } from '@tauri-apps/api/core';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import { onMount } from 'svelte';
  import SelectedItem from './SelectedItem.svelte';
  import SearchPanel from './SearchPanel.svelte';
  import './app.css';

  type OpenDirectory = {
    path: string;
    scan: { folders: number; files: number; unreadable: number };
  };
  const desktop = isTauri();
  let directory = $state<OpenDirectory | null>(null);
  let busy = $state(false);
  let itemBusy = $state(false);
  let searchBusy = $state(false);
  let issue = $state('');

  async function act(operation: () => Promise<void>) {
    if (busy || itemBusy || searchBusy) return;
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

  function openDirectory(startup = false) {
    return act(async () => {
      const opened = await invoke<OpenDirectory | null>('open_directory', {
        startup,
      });
      if (!opened) return;
      directory = opened;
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
      disabled={!desktop || busy || itemBusy || searchBusy}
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
    {#key directory}
      <SearchPanel disabled={busy || itemBusy} bind:busy={searchBusy}>
        {#snippet itemPanel()}
          <SelectedItem disabled={busy || searchBusy} bind:busy={itemBusy} />
        {/snippet}
      </SearchPanel>
    {/key}
  {:else}
    <section class="panel welcome" aria-labelledby="welcome-title">
      <span class="welcome-icon">
        <FolderOpen size={26} aria-hidden="true" />
      </span>
      <h2 id="welcome-title">Open an archive</h2>
      <p>Choose a directory to tag files and mount searches in Explorer.</p>
    </section>
  {/if}

  <p class="feedback" role="status">{busy ? 'Opening directory…' : ''}</p>
  {#if issue}<p class="notice error" role="alert">{issue}</p>{/if}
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
</style>
