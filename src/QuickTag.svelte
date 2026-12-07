<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick } from 'svelte';
  import TagChips, { type TagAssignment } from './TagChips.svelte';
  import { protectComposition } from './input';

  type Target =
    | {
        kind: 'single';
        name: string;
        path: string;
        tags: TagAssignment[];
        folder: boolean;
      }
    | { kind: 'batch'; count: number; includes_folder: boolean };
  let item = $state<Target | null>(null);
  let input = $state<HTMLInputElement>();
  let tag = $state('');
  let issue = $state('');
  let saving = $state(false);

  async function load() {
    try {
      item = await invoke<Target>('load_quick_tag');
      await tick();
      input?.focus();
    } catch (error) {
      issue = String(error);
    }
  }

  async function dismiss() {
    try {
      await invoke('dismiss_quick_tag');
    } catch (error) {
      issue = String(error);
    }
  }

  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!item || saving || !tag.trim()) return;
    saving = true;
    issue = '';
    try {
      await invoke('save_quick_tag', { tag });
      await dismiss();
    } catch (error) {
      issue = String(error);
    } finally {
      saving = false;
    }
    await tick();
    input?.focus();
  }

  function onKeydown(event: KeyboardEvent) {
    if (
      event.key === 'Escape' &&
      !event.isComposing &&
      event.keyCode !== 229 &&
      !saving
    ) {
      event.preventDefault();
      void dismiss();
    }
  }

  onMount(() => {
    void load();
  });
</script>

<svelte:window onkeydown={onKeydown} />

<main aria-labelledby="quick-tag-title">
  <h1 id="quick-tag-title">
    {item?.kind === 'batch'
      ? `Add a tag to ${item.count.toLocaleString()} items`
      : 'Add a tag'}
  </h1>
  {#if item?.kind === 'single'}
    <p class="item-name" title={item.name}>{item.name}</p>
    <p class="item-path muted" title={item.path}>{item.path}</p>
    {#if item.tags.length}
      <div class="existing-tags"><TagChips tags={item.tags} /></div>
    {/if}
  {:else if !item && !issue}
    <p class="muted" role="status">Opening item…</p>
  {/if}
  {#if item?.kind === 'single' ? item.folder : item?.includes_folder}
    <p class="muted">
      Folder tags also apply to all contents of the original folder.
    </p>
  {/if}
  <form onsubmit={submit}>
    <label for="quick-tag-input">Tag</label>
    <input
      id="quick-tag-input"
      class="app-input"
      bind:this={input}
      bind:value={tag}
      onkeydown={protectComposition}
      disabled={!item || saving}
    />
    {#if issue}<p class="notice error" role="alert">{issue}</p>{/if}
    <div class="action-row">
      <button
        class="btn app-button"
        type="button"
        onclick={dismiss}
        disabled={saving}
      >
        Cancel
      </button>
      <button
        class="btn app-button primary"
        type="submit"
        disabled={!item || saving || !tag.trim()}
      >
        {saving ? 'Saving…' : 'Add tag'}
      </button>
    </div>
  </form>
</main>

<style>
  main {
    padding: 1.25rem;
  }
  h1 {
    font-size: 1.25rem;
    font-weight: 700;
    margin-bottom: 0.625rem;
  }
  .item-name,
  .item-path {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .item-name {
    font-weight: 600;
  }
  .item-path {
    font-size: 0.875rem;
  }
  .existing-tags {
    max-height: 4.5rem;
    margin-top: 0.5rem;
    overflow: auto;
  }
  form {
    display: grid;
    gap: 0.5rem;
    margin-top: 1rem;
  }
  .action-row {
    justify-content: flex-end;
    margin-top: 0.375rem;
  }
  .notice {
    white-space: pre-line;
    overflow-wrap: anywhere;
  }
</style>
