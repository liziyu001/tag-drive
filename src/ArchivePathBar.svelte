<script lang="ts">
  import FolderOpen from '@lucide/svelte/icons/folder-open';
  import { Menu, Portal } from '@skeletonlabs/skeleton-svelte';
  import { tick } from 'svelte';
  import { protectComposition } from './input';

  let {
    value = $bindable(''),
    disabled,
    issue,
    onPath,
    onBrowse,
  }: {
    value?: string;
    disabled: boolean;
    issue: string;
    onPath: (path: string) => Promise<void>;
    onBrowse: (kind: 'file' | 'folder') => Promise<void>;
  } = $props();
  let input = $state<HTMLInputElement>();
  let browseButton = $state<HTMLButtonElement>();

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (disabled || !value) return;
    await onPath(value);
    await tick();
    if (document.activeElement === document.body)
      input?.focus({ preventScroll: true });
  }

  async function browse(kind: string) {
    if (disabled || (kind !== 'file' && kind !== 'folder')) return;
    await onBrowse(kind);
    await tick();
    if (document.activeElement === document.body) {
      browseButton?.focus({ preventScroll: true });
    }
  }
</script>

<form onsubmit={submit} aria-label="Select an archive item">
  <label for="archive-item-path">Item path</label>
  <div class="field-row">
    <input
      id="archive-item-path"
      class="app-input"
      placeholder="Paste a file or folder path"
      bind:this={input}
      bind:value
      onkeydown={protectComposition}
      aria-invalid={!!issue}
      aria-describedby={issue ? 'archive-path-issue' : undefined}
      {disabled}
    />
    <button type="submit" class="btn app-button" disabled={disabled || !value}>
      Select
    </button>
    <Menu
      positioning={{ placement: 'bottom-end' }}
      onSelect={({ value: kind }) => browse(kind)}
    >
      <Menu.Trigger type="button" class="btn app-button" {disabled}>
        {#snippet element(attributes)}
          <button {...attributes} bind:this={browseButton}>
            <FolderOpen size={17} aria-hidden="true" /> Browse
          </button>
        {/snippet}
      </Menu.Trigger>
      <Portal>
        <Menu.Positioner class="history-menu-positioner">
          <Menu.Content
            class="history-menu"
            aria-label="Browse for an archive item"
          >
            <Menu.Item value="file" class="history-menu-item">
              <Menu.ItemText>Select file</Menu.ItemText>
            </Menu.Item>
            <Menu.Item value="folder" class="history-menu-item">
              <Menu.ItemText>Select folder</Menu.ItemText>
            </Menu.Item>
          </Menu.Content>
        </Menu.Positioner>
      </Portal>
    </Menu>
  </div>
  {#if issue}<p id="archive-path-issue" class="notice error" role="alert">
      {issue}
    </p>{/if}
</form>

<style>
  .notice {
    margin-top: 0.5rem;
  }
</style>
