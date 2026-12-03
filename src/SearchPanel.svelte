<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';

  let { disabled }: { disabled: boolean } = $props();
  let expression = $state('');
  let count = $state<number | null>(null);
  let busy = $state(false);
  let issue = $state('');

  async function runSearch() {
    if (disabled || busy) return;
    busy = true;
    issue = '';
    count = null;
    try {
      count = await invoke<number>('run_search', { expression });
    } catch (error) {
      issue = String(error);
    } finally {
      busy = false;
    }
  }
</script>

<section aria-labelledby="search-heading">
  <h2 id="search-heading">Search tags</h2>
  <form
    onsubmit={(event) => {
      event.preventDefault();
      void runSearch();
    }}
  >
    <label for="tag-query">Tag query</label>
    <input
      id="tag-query"
      aria-describedby="query-hint"
      bind:value={expression}
      oninput={() => {
        count = null;
        issue = '';
      }}
      disabled={disabled || busy}
    />
    <button type="submit" disabled={disabled || busy}>Search</button>
  </form>
  <p id="query-hint">
    Require <code>+film</code>, exclude <code>-duplicate</code>, or match any of
    <code>|rare |remastered</code>. Quote a name like
    <code>+"director's cut"</code>. Leave the query blank to find all tracked
    items.
  </p>
  <p role="status">
    {#if busy}Searching…{:else if count === 0}No matching tracked items.{:else if count !== null}
      {count.toLocaleString()} {count === 1 ? 'match' : 'matches'}.
    {/if}
  </p>
  {#if issue}<p role="alert">{issue}</p>{/if}
</section>

<style>
  section {
    margin-block: 1.75rem;
  }
  form {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem;
  }
  input {
    flex: 1 1 16rem;
    min-width: 0;
  }
  input,
  button {
    font: inherit;
    padding: 0.25rem 0.5rem;
  }
</style>
