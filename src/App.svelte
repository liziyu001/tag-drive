<script lang="ts">
  import { invoke, isTauri } from '@tauri-apps/api/core';
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import { onMount, tick } from 'svelte';
  import ArchiveTree from './ArchiveTree.svelte';
  import MountStrip, { type MountInfo } from './MountStrip.svelte';
  import SelectedItem from './SelectedItem.svelte';
  import SearchPanel from './SearchPanel.svelte';
  import { createScopedTags } from './scopedTags.svelte';
  import './app.css';

  type OpenDirectory = {
    path: string;
    scope_id: number;
    scan: { folders: number; files: number; unreadable: number };
  };
  const desktop = isTauri();
  const tags = createScopedTags();
  let directory = $state<OpenDirectory | null>(null);
  let busy = $state(false);
  let itemBusy = $state(false);
  let searchBusy = $state(false);
  let issue = $state('');
  let previewPath = $state<string | undefined>();
  let mounted = $state<MountInfo | null>(null);
  let mountReady = $state(false);
  let mountPending = $state('');
  let mountIssue = $state('');
  const locked = $derived(busy || itemBusy || searchBusy || !!mountPending);

  async function act(operation: () => Promise<void>) {
    if (locked) return;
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

  async function openDirectory(startup = false) {
    let openedDirectory = false;
    await act(async () => {
      const opened = await invoke<OpenDirectory | null>('open_directory', {
        startup,
      });
      if (!opened) return;
      directory = opened;
      previewPath = undefined;
      void tags.refresh();
      openedDirectory = true;
    });
    if (startup) return;
    await tick();
    document
      .getElementById(openedDirectory ? 'search-heading' : 'open-directory')
      ?.focus();
  }

  async function refreshMount() {
    try {
      mounted = await invoke<MountInfo | null>('get_mount_info');
    } catch (error) {
      mountIssue = String(error);
    } finally {
      mountReady = true;
    }
  }

  async function manageMount(
    pending: string,
    operation: () => Promise<void>,
    target: string,
  ) {
    if (locked || !mountReady) return;
    mountPending = pending;
    mountIssue = '';
    try {
      await operation();
    } catch (error) {
      mountIssue = String(error);
    } finally {
      mountPending = '';
    }
    await tick();
    document.getElementById(mountIssue ? 'mount-error' : target)?.focus();
  }

  function startMount(expression: string) {
    return manageMount(
      'Mounting search…',
      async () => {
        try {
          mounted = await invoke<MountInfo>('start_mount', { expression });
        } finally {
          void tags.refresh();
        }
      },
      'open-mount',
    );
  }

  function openExplorer() {
    return manageMount(
      'Opening Explorer…',
      async () => {
        await invoke('open_mount');
      },
      'open-mount',
    );
  }

  function unmount() {
    return manageMount(
      'Unmounting search…',
      async () => {
        await invoke('unmount_search');
        mounted = null;
      },
      'tag-query',
    );
  }

  onMount(() => {
    if (!desktop) return;
    void refreshMount();
    void openDirectory(true);
    return tags.invalidate;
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
      id="open-directory"
      class="btn app-button {directory ? '' : 'primary'}"
      disabled={!desktop || locked}
      onclick={() => openDirectory()}
    >
      <FolderOpen size={18} aria-hidden="true" /> Open directory
    </button>
  </div>
</header>

<main class="workspace-shell">
  {#if desktop}
    <MountStrip
      {mounted}
      disabled={locked}
      pending={mountPending}
      issue={mountIssue}
      onOpen={openExplorer}
      onUnmount={unmount}
    />
    <p class="feedback" role="status">{busy ? 'Opening directory…' : ''}</p>
    {#if issue}<p class="notice error" role="alert">{issue}</p>{/if}
  {/if}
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
      <SearchPanel
        scopedTags={tags.state}
        onCatalogChange={tags.refresh}
        disabled={busy || itemBusy || !!mountPending}
        bind:busy={searchBusy}
        mountUnavailable={!mountReady || mounted !== null}
        onMountSearch={startMount}
      >
        {#snippet itemPanel()}
          {#if import.meta.env.DEV || import.meta.env.VITE_ARCHIVE_TREE_PREVIEW === '1'}
            <section class="panel" style:grid-area="item">
              <h2>Archive tree preview</h2>
              <ArchiveTree
                root={directory?.path ?? ''}
                scopeId={directory?.scope_id ?? 0}
                selectedPath={previewPath}
                disabled={false}
                onSelect={(path) => {
                  previewPath = path;
                }}
              />
            </section>
          {:else}
            <SelectedItem
              onCatalogChange={tags.refresh}
              disabled={busy || searchBusy || !!mountPending}
              bind:busy={itemBusy}
            />
          {/if}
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
