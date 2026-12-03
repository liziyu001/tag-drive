<script lang="ts">
  import { invoke, isTauri } from '@tauri-apps/api/core';
  import { onMount } from 'svelte';

  let status = $state('Checking the desktop connection…');

  onMount(async () => {
    if (!isTauri()) {
      status =
        'Browser preview. Run npm run tauri dev to connect to Rust and SQLite.';
      return;
    }

    try {
      status = await invoke<string>('hello');
    } catch (error) {
      status = `Desktop check failed: ${String(error)}`;
    }
  });
</script>

<main>
  <h1>Tag Drive</h1>
  <p role="status">{status}</p>
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: system-ui, sans-serif;
  }

  main {
    max-width: 40rem;
    margin: 3rem auto;
    padding: 0 1.5rem;
  }
</style>
