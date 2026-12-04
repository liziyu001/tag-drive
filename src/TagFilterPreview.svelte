<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';
  import TagFilter from './TagFilter.svelte';
  import {
    createScopedTags,
    type QueryGroups,
    type TagGroup,
  } from './scopedTags.svelte';

  const tags = createScopedTags();
  let groups = $state<QueryGroups>({ all: [], any: [], none: [] });
  let expression = $state('');
  let formatError = $state('');
  let revision = 0;

  async function change(group: TagGroup, name: string, add: boolean) {
    groups[group] = add
      ? [...groups[group], name]
      : groups[group].filter((tag) => tag !== name);
    const request = ++revision;
    try {
      const result = await invoke<string>('format_tag_query', {
        groups: $state.snapshot(groups),
      });
      if (request === revision) {
        expression = result;
        formatError = '';
      }
    } catch (error) {
      if (request === revision) formatError = String(error);
    }
  }

  onMount(() => tags.invalidate);
</script>

<details
  ontoggle={(event) => {
    if (event.currentTarget.open) void tags.refresh();
  }}
>
  <summary>Graphical filter preview</summary>
  <TagFilter
    {groups}
    {...tags.state}
    onChange={change}
    onRetry={tags.refresh}
  />
  <label for="preview-expression">Generated query</label>
  <input
    id="preview-expression"
    class="app-input"
    value={expression}
    readonly
  />
  {#if formatError}<p class="notice error" role="alert">{formatError}</p>{/if}
</details>
