<script lang="ts">
  import { tick } from 'svelte';
  import { protectComposition } from './input';
  import {
    applyTagSuggestion,
    queryTermAt,
    suggestTags,
  } from './queryAutocomplete';
  import type { ScopedTags } from './scopedTags.svelte';

  let {
    text,
    tags,
    disabled,
    composing,
    onText,
    onCompositionStart,
    onCompositionEnd,
    input = $bindable<HTMLInputElement>(),
  }: {
    text: string;
    tags: ScopedTags;
    disabled: boolean;
    composing: boolean;
    onText: (text: string) => void;
    onCompositionStart: () => void;
    onCompositionEnd: (text: string) => void;
    input?: HTMLInputElement;
  } = $props();

  const listId = 'tag-suggestions';
  let focused = $state(false);
  let dismissed = $state(false);
  let caret = $state<number | null>(null);
  let observedText = $state('');
  let highlighted = $state(-1);

  const term = $derived(
    focused &&
      !disabled &&
      !composing &&
      !dismissed &&
      !tags.loading &&
      !tags.issue &&
      text === observedText &&
      caret !== null
      ? queryTermAt(text, caret)
      : null,
  );
  const suggestions = $derived(
    term ? suggestTags(tags.entries, term.prefix) : [],
  );
  const optionId = (index: number) => `${listId}-${index}`;
  const active = $derived(highlighted < suggestions.length ? highlighted : -1);

  function capture(target: HTMLInputElement, reopen = false) {
    const next =
      target.selectionStart === target.selectionEnd
        ? target.selectionStart
        : null;
    if (next !== caret || target.value !== observedText || reopen) {
      highlighted = -1;
      dismissed = false;
    }
    caret = next;
    observedText = target.value;
  }

  async function accept(index: number) {
    const suggestion = suggestions[index];
    if (!term || !suggestion) return;
    const edit = applyTagSuggestion(text, term, suggestion.literal);
    dismissed = true;
    highlighted = -1;
    observedText = edit.text;
    caret = edit.caret;
    onText(edit.text);
    await tick();
    if (input?.value === edit.text) {
      input.focus();
      input.setSelectionRange(edit.caret, edit.caret);
    }
  }

  async function keydown(event: KeyboardEvent) {
    protectComposition(event);
    if (
      composing ||
      event.isComposing ||
      event.keyCode === 229 ||
      !suggestions.length
    )
      return;

    if (event.key === 'Escape') {
      event.preventDefault();
      dismissed = true;
      highlighted = -1;
    } else if (event.key === 'Enter' && active >= 0) {
      event.preventDefault();
      await accept(active);
    } else if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
      event.preventDefault();
      if (event.key === 'ArrowDown') {
        highlighted = (active + 1) % suggestions.length;
      } else {
        highlighted = active <= 0 ? suggestions.length - 1 : active - 1;
      }
      await tick();
      document
        .getElementById(optionId(highlighted))
        ?.scrollIntoView({ block: 'nearest' });
    }
  }
</script>

<div class="query-field">
  <input
    id="tag-query"
    class="app-input"
    placeholder="+film -duplicate"
    bind:this={input}
    value={text}
    role="combobox"
    aria-autocomplete="list"
    aria-expanded={suggestions.length > 0}
    aria-controls={suggestions.length ? listId : undefined}
    aria-activedescendant={active >= 0 ? optionId(active) : undefined}
    onfocus={(event) => {
      focused = true;
      capture(event.currentTarget, true);
    }}
    onblur={() => {
      focused = false;
    }}
    onclick={(event) => capture(event.currentTarget, true)}
    onselect={(event) => capture(event.currentTarget)}
    onkeyup={(event) => capture(event.currentTarget)}
    oninput={(event) => {
      capture(event.currentTarget, true);
      onText(event.currentTarget.value);
    }}
    oncompositionstart={onCompositionStart}
    oncompositionend={(event) => {
      capture(event.currentTarget, true);
      onCompositionEnd(event.currentTarget.value);
    }}
    onkeydown={keydown}
    {disabled}
  />
  {#if suggestions.length}
    <ul
      id={listId}
      class="suggestions"
      role="listbox"
      aria-label="Tag suggestions"
    >
      {#each suggestions as suggestion, index (suggestion.name)}
        <li role="presentation">
          <button
            type="button"
            id={optionId(index)}
            role="option"
            tabindex="-1"
            aria-selected={active === index}
            onmousedown={(event) => event.preventDefault()}
            onclick={() => accept(index)}
          >
            <span>{suggestion.name}</span>
            <span class="muted" aria-label={`${suggestion.count} items`}>
              {suggestion.count.toLocaleString()}
            </span>
          </button>
        </li>
      {/each}
    </ul>
  {/if}
</div>

<style>
  .query-field {
    position: relative;
    flex: 1 1 10rem;
    min-width: 0;
  }

  input {
    width: 100%;
    font-family: var(--app-mono);
  }

  .suggestions {
    position: absolute;
    z-index: 4;
    inset-inline: 0;
    top: calc(100% + 0.3125rem);
    max-height: 14rem;
    overflow: auto;
    padding: 0.25rem;
    border: 1px solid var(--app-input-border);
    border-radius: var(--app-radius);
    background: var(--app-surface);
    box-shadow: 0 4px 16px #0c1a3229;
  }

  .suggestions button {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.5rem;
    width: 100%;
    min-height: var(--app-control);
    padding: 0.375rem 0.625rem;
    border-radius: 6px;
    text-align: start;
    overflow-wrap: anywhere;
  }

  .suggestions button:hover,
  .suggestions button[aria-selected='true'] {
    background: var(--app-tint);
    outline: 2px solid var(--app-focus);
    outline-offset: -2px;
  }
</style>
