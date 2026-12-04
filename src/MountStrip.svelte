<script module lang="ts">
  export type MountInfo = {
    root: string;
    directory: string;
    expression: string;
  };
</script>

<script lang="ts">
  import ExternalLink from '@lucide/svelte/icons/external-link';
  import HardDrive from '@lucide/svelte/icons/hard-drive';
  import Unplug from '@lucide/svelte/icons/unplug';

  let {
    mounted,
    disabled,
    pending,
    issue,
    onOpen,
    onUnmount,
  }: {
    mounted: MountInfo | null;
    disabled: boolean;
    pending: string;
    issue: string;
    onOpen: () => void;
    onUnmount: () => void;
  } = $props();
</script>

<div class="mount-region">
  {#if mounted}
    <section class="mount" aria-label="Mounted search">
      <span class="drive-icon"><HardDrive size={21} aria-hidden="true" /></span>
      <div class="drive-details">
        <div class="drive-line">
          <strong>{mounted.root}</strong>
          <span class="mounted-label">Mounted</span>
          <code>{mounted.expression || 'All tracked items'}</code>
        </div>
        <p class="mount-path">{mounted.directory}</p>
      </div>
      <div class="action-row">
        <button
          id="open-mount"
          type="button"
          class="btn app-button"
          {disabled}
          onclick={onOpen}
        >
          <ExternalLink size={17} aria-hidden="true" /> Open in Explorer
        </button>
        <button
          type="button"
          class="btn app-button ghost"
          {disabled}
          onclick={onUnmount}
        >
          <Unplug size={17} aria-hidden="true" /> Unmount
        </button>
      </div>
    </section>
  {/if}
  <p class="feedback" role="status">{pending}</p>
  {#if issue}<p
      id="mount-error"
      tabindex="-1"
      class="notice error"
      role="alert"
    >
      {issue}
    </p>{/if}
</div>

<style>
  .mount-region:has(.mount, .notice, .feedback:not(:empty)) {
    display: grid;
    gap: 0.5rem;
    margin-bottom: 1.25rem;
  }

  .mount {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.75rem;
    padding: 0.75rem;
    border: 1px solid var(--app-confirm-border);
    border-radius: var(--app-radius);
    background: var(--app-confirm-bg);
  }

  .drive-icon {
    display: grid;
    place-items: center;
    width: 2.5rem;
    height: 2.5rem;
    border: 1px solid var(--app-confirm-border);
    border-radius: var(--app-radius);
    color: var(--app-confirm);
  }

  .drive-details {
    flex: 1 1 14rem;
    min-width: 0;
  }

  .drive-line {
    display: flex;
    align-items: baseline;
    flex-wrap: wrap;
    gap: 0.25rem 0.625rem;
    overflow-wrap: anywhere;
  }

  strong,
  code {
    font-family: var(--app-mono);
  }

  .mounted-label {
    color: var(--app-confirm);
    font-weight: 600;
  }

  .mount-path {
    color: var(--app-muted);
    font-size: 0.875rem;
    overflow-wrap: anywhere;
  }
</style>
