<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import {
    createTreeViewCollection,
    TreeView,
  } from '@skeletonlabs/skeleton-svelte';
  import ChevronRight from '@lucide/svelte/icons/chevron-right';
  import File from '@lucide/svelte/icons/file';
  import Folder from '@lucide/svelte/icons/folder';
  import { onMount, tick } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';

  type Entry = { path: string; name: string; folder: boolean };
  type Node = Entry & { children?: Node[]; detail?: string; failed?: boolean };
  type Branch = { children?: Entry[]; issue?: string };

  let {
    root,
    scopeId,
    selectedPaths,
    disabled,
    onSelect,
  }: {
    root: string;
    scopeId: number;
    selectedPaths: string[];
    disabled: boolean;
    onSelect: (paths: string[]) => void;
  } = $props();

  const rowHeight = 34;
  const indentWidth = 14;
  const overscan = 6;
  let viewport = $state<HTMLDivElement>();
  let height = $state(0);
  let top = $state(0);
  let contentWidth = $state(0);
  let expanded = $state<string[]>([]);
  let focused = $state<string | null>(null);
  let branches = $state.raw<Record<string, Branch>>({});
  const pending = new SvelteMap<string, Promise<Branch>>();
  let disposed = false;
  let revealRevision = 0;

  function asNode(entry: Entry): Node {
    const branch = branches[entry.path];
    return {
      ...entry,
      children: branch?.children?.map(asNode),
      detail:
        branch?.issue ??
        (branch?.children?.length === 0
          ? 'Empty folder'
          : branch && !branch.children
            ? 'Loading…'
            : undefined),
      failed: !!branch?.issue,
    };
  }

  const collection = $derived(
    createTreeViewCollection<Node>({
      nodeToValue: (node) => node.path,
      nodeToString: (node) => node.name,
      nodeToChildrenCount: (node) => (node.folder ? 1 : 0),
      rootNode: {
        path: '',
        name: '',
        folder: true,
        children: [
          asNode({
            path: root,
            name: root.split(/[\\/]/).filter(Boolean).at(-1) ?? root,
            folder: true,
          }),
        ],
      },
    }),
  );
  const rows = $derived.by(() => {
    const visible: { node: Node; indexPath: number[] }[] = [];
    const open = new Set(expanded);
    collection.visit({
      skip: ({ indexPath }) =>
        collection
          .getValuePath(indexPath)
          .slice(0, -1)
          .some((path) => !open.has(path)),
      onEnter: (node, indexPath) => {
        visible.push({ node, indexPath });
      },
    });
    return visible;
  });

  function load(path: string, refresh = false): Promise<Branch> {
    const request = pending.get(path);
    if (request) return request;
    const existing = branches[path];
    if (!refresh && existing?.children) return Promise.resolve(existing);
    branches = { ...branches, [path]: {} };
    const task = invoke<Entry[]>('list_archive_children', { scopeId, path })
      .then(
        (children): Branch => ({ children }),
        (error): Branch => ({ issue: String(error) }),
      )
      .then((branch) => {
        if (!disposed) branches = { ...branches, [path]: branch };
        return branch;
      })
      .finally(() => pending.delete(path));
    pending.set(path, task);
    return task;
  }

  function changeExpanded(paths: string[]) {
    const opened = paths.filter((path) => !expanded.includes(path));
    expanded = paths;
    for (const path of opened) void load(path);
  }

  function scrollToIndex(index: number) {
    if (!viewport || index < 0) return;
    const start = index * rowHeight;
    const end = start + rowHeight;
    if (start < viewport.scrollTop) viewport.scrollTop = start;
    else if (end > viewport.scrollTop + viewport.clientHeight) {
      viewport.scrollTop = end - viewport.clientHeight;
    }
    top = viewport.scrollTop;
  }

  function selectRange(event: MouseEvent) {
    if (!event.shiftKey || event.ctrlKey || event.metaKey || event.button !== 0)
      return;
    const target = event.target as Element;
    if (target.closest('.chevron')) return;
    const row = target.closest<HTMLElement>('.tree-row');
    if (!row?.dataset.value) return;
    const end = rows.findIndex(({ node }) => node.path === row.dataset.value);
    if (end < 0) return;
    event.stopPropagation();
    event.preventDefault();
    if (disabled) return;
    row.focus({ preventScroll: true });
    const anchor = selectedPaths[0] ?? row.dataset.value;
    const start = rows.findIndex(({ node }) => node.path === anchor);
    if (start < 0) {
      onSelect([row.dataset.value]);
      return;
    }
    const range = rows
      .slice(Math.min(start, end), Math.max(start, end) + 1)
      .map(({ node }) => node.path);
    onSelect([anchor, ...range.filter((path) => path !== anchor)]);
  }

  export async function reveal(path: string, ancestors: string[]) {
    const request = ++revealRevision;
    for (const [index, parent] of ancestors.entries()) {
      if (!expanded.includes(parent)) expanded = [...expanded, parent];
      const next = ancestors[index + 1] ?? path;
      let branch = await load(parent);
      if (disposed || request !== revealRevision) return;
      if (
        branch.children &&
        !branch.children.some((entry) => entry.path === next)
      ) {
        branch = await load(parent, true);
      }
      if (
        disposed ||
        request !== revealRevision ||
        !branch.children?.some((entry) => entry.path === next)
      )
        return;
    }
    await tick();
    if (!disposed && request === revealRevision) {
      scrollToIndex(rows.findIndex(({ node }) => node.path === path));
    }
  }

  export function cancelReveal() {
    revealRevision++;
  }

  const windowedRows = $derived.by(() => {
    const first = Math.max(0, Math.floor(top / rowHeight) - overscan);
    const last = Math.min(
      rows.length,
      Math.ceil((top + height) / rowHeight) + overscan,
    );
    const mounted = rows
      .slice(first, last)
      .map((row, offset) => ({ ...row, index: first + offset }));
    const focusedIndex = rows.findIndex(
      ({ node }) => node.path === (focused ?? root),
    );
    if (focusedIndex >= 0 && (focusedIndex < first || focusedIndex >= last)) {
      mounted.push({ ...rows[focusedIndex], index: focusedIndex });
    }
    return mounted.sort((a, b) => a.index - b.index);
  });

  onMount(() => {
    changeExpanded([root]);
    return () => {
      disposed = true;
    };
  });

  $effect(() => {
    if (!viewport) return;
    const context = document.createElement('canvas').getContext('2d');
    if (!context) return;
    const { fontWeight, fontSize, fontFamily } = getComputedStyle(viewport);
    context.font = `${fontWeight} ${fontSize} ${fontFamily}`;
    const rem = parseFloat(getComputedStyle(document.documentElement).fontSize);
    // Both row types reserve the same width for padding, gaps, and icons.
    const rowChrome = 16 + 2.875 * rem;
    let width = 0;
    // Keep the horizontal range stable as rows enter and leave the viewport.
    for (const { node, indexPath } of rows) {
      const indent = (indexPath.length - 1) * indentWidth;
      width = Math.max(
        width,
        indent + rowChrome + context.measureText(node.name).width,
      );
    }
    contentWidth = Math.ceil(width);
  });
</script>

<TreeView
  {collection}
  selectionMode="multiple"
  expandOnClick={false}
  expandedValue={expanded}
  selectedValue={selectedPaths}
  defaultFocusedValue={root}
  onFocusChange={({ focusedValue }) => {
    focused = focusedValue;
  }}
  onExpandedChange={({ expandedValue }) => changeExpanded(expandedValue)}
  onSelectionChange={({ selectedValue }) => {
    if (!disabled) onSelect(selectedValue);
  }}
  scrollToIndexFn={({ index }) => scrollToIndex(index)}
>
  <TreeView.Label class="sr-only">Archive items</TreeView.Label>
  <TreeView.Tree>
    {#snippet element(attributes)}
      <div
        {...attributes}
        class="archive-tree"
        bind:this={viewport}
        bind:clientHeight={height}
        onclickcapture={selectRange}
        onscroll={() => {
          if (viewport) top = viewport.scrollTop;
        }}
      >
        <div
          class="extent"
          role="presentation"
          style:height={`${rows.length * rowHeight}px`}
          style:min-width={`${contentWidth}px`}
        >
          {#each windowedRows as { node: entry, indexPath, index } (entry.path)}
            {@const siblingCount =
              collection.at(indexPath.slice(0, -1))?.children?.length ?? 1}
            <div
              class="placed"
              role="presentation"
              data-row={index}
              style:top={`${index * rowHeight}px`}
              style:height={`${rowHeight}px`}
              style:--indent={`${(indexPath.length - 1) * indentWidth}px`}
            >
              <TreeView.NodeProvider value={{ node: entry, indexPath }}>
                {#if entry.folder}
                  <TreeView.Branch
                    aria-posinset={(indexPath.at(-1) ?? 0) + 1}
                    aria-setsize={siblingCount}
                  >
                    <TreeView.BranchControl
                      class="tree-row"
                      aria-label={entry.name}
                      title={entry.path}
                    >
                      <button
                        type="button"
                        class="chevron"
                        tabindex="-1"
                        aria-label={expanded.includes(entry.path)
                          ? `Collapse ${entry.name}`
                          : `Expand ${entry.name}`}
                        onclick={(event) => {
                          event.stopPropagation();
                          event.currentTarget.parentElement?.focus({
                            preventScroll: true,
                          });
                          changeExpanded(
                            expanded.includes(entry.path)
                              ? expanded.filter((path) => path !== entry.path)
                              : [...expanded, entry.path],
                          );
                        }}
                      >
                        <ChevronRight
                          size={15}
                          class={expanded.includes(entry.path)
                            ? 'rotate-90'
                            : ''}
                        />
                      </button>
                      <Folder size={16} class="row-icon" aria-hidden="true" />
                      <span class="row-name">{entry.name}</span>
                      {#if expanded.includes(entry.path) && entry.detail}
                        <span
                          class:error={entry.failed}
                          class="detail"
                          title={entry.failed ? entry.detail : undefined}
                          role="status"
                        >
                          {entry.failed
                            ? 'Unavailable. Reopen to retry.'
                            : entry.detail}
                        </span>
                      {/if}
                    </TreeView.BranchControl>
                  </TreeView.Branch>
                {:else}
                  <TreeView.Item
                    class="tree-row file"
                    title={entry.path}
                    aria-posinset={(indexPath.at(-1) ?? 0) + 1}
                    aria-setsize={siblingCount}
                  >
                    <File size={16} class="row-icon" aria-hidden="true" />
                    <span class="row-name">{entry.name}</span>
                  </TreeView.Item>
                {/if}
              </TreeView.NodeProvider>
            </div>
          {/each}
        </div>
      </div>
    {/snippet}
  </TreeView.Tree>
</TreeView>

<style>
  .archive-tree {
    display: block;
    contain: inline-size;
    width: 100%;
    min-width: 0;
    border: 1px solid var(--app-border);
    border-radius: var(--app-radius);
    max-height: clamp(10rem, 34vh, 18rem);
    overflow: auto;
    overscroll-behavior: contain;
    scrollbar-gutter: stable;
  }

  .extent {
    position: relative;
    flex: none;
  }
  .placed {
    position: absolute;
    inset-inline: 0;
  }
  .placed :global([data-part='branch']) {
    height: 100%;
  }
  .placed :global(.tree-row) {
    display: flex;
    align-items: center;
    gap: 0.375rem;
    height: 100%;
    padding-inline: calc(0.375rem + var(--indent)) 0.375rem;
    cursor: pointer;
    user-select: none;
    color: var(--app-text);
  }
  .placed :global(.tree-row.file) {
    padding-inline-start: calc(2.125rem + var(--indent));
  }
  .placed :global(.tree-row:hover) {
    background: var(--app-muted-surface);
  }
  .placed :global(.tree-row[data-selected]) {
    background: var(--app-tint);
  }
  .placed :global(.tree-row:focus-visible) {
    outline-offset: -2px;
  }
  .placed :global(.row-icon) {
    flex: none;
  }
  .chevron {
    display: grid;
    place-items: center;
    width: 1.375rem;
    height: 1.75rem;
    flex-shrink: 0;
  }
  .row-name,
  .detail {
    flex: none;
    white-space: pre;
  }
  .detail {
    color: var(--app-muted);
    font-size: 0.8rem;
  }
  .detail.error {
    color: var(--app-danger);
  }
</style>
