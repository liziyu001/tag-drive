<script module lang="ts">
  export type TagAssignment = {
    name: string;
    explicit: boolean;
    inherited_from: string[];
  };
</script>

<script lang="ts">
  import X from '@lucide/svelte/icons/x';

  let {
    tags,
    disabled = false,
    onRemove,
  }: {
    tags: TagAssignment[];
    disabled?: boolean;
    onRemove?: (name: string) => void;
  } = $props();
</script>

{#if tags.some((tag) => tag.inherited_from.length)}
  <p class="legend muted">Inherited tags come from a parent folder.</p>
{/if}
<ul class="chips" aria-label="Assigned tags" role="list">
  {#each tags as tag (tag.name)}
    <li class="chip" class:inherited={!tag.explicit}>
      <span>{tag.name}</span>
      {#if tag.explicit && onRemove}
        <button
          type="button"
          class="chip-remove"
          {disabled}
          aria-label={`Remove direct assignment of ${tag.name}`}
          onclick={() => onRemove?.(tag.name)}
        >
          <X size={16} aria-hidden="true" />
        </button>
      {/if}
      {#each tag.inherited_from as source (source)}
        <span class="source">Inherited from {source}</span>
      {/each}
    </li>
  {/each}
</ul>

<style>
  .chips {
    display: flex;
    flex-wrap: wrap;
    gap: 0.375rem;
  }
  .chip {
    display: inline-flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.25rem;
    max-width: 100%;
    padding: 0.2rem 0.5rem;
    border: 1px solid var(--app-border);
    border-radius: var(--app-radius);
    background: var(--app-tint);
    overflow-wrap: anywhere;
  }
  .inherited {
    border-color: var(--app-accent);
    background: var(--app-muted-surface);
  }
  .legend,
  .source {
    font-size: 0.8125rem;
  }
  .legend {
    margin-bottom: 0.25rem;
  }
  .source {
    flex-basis: 100%;
  }
  .chip-remove {
    padding: 0.2rem;
    border-radius: var(--app-radius);
    cursor: pointer;
  }
  .chip-remove:hover {
    background: var(--app-muted-surface);
  }
</style>
