# Spec Delta: Archive item picker — V1

Status: approved for planning

Baseline [desktop tagging workflow](SPEC-frontend-redesign.md#acceptance-checks) and [archive scope and tagging rules](capability-map.md#confirmed-behavior).

## Objective

Make it easy to tag several nearby files or folders without reopening the Windows picker each time. Put a compact tree, a path field, and a **Browse** control in the existing **Selected item** panel. All three use the same selected item and tag controls.

## Selection and navigation

- The tree starts at the opened archive. The root is selectable. Every subdirectory starts collapsed and has a chevron to expand or collapse it. Clicking the folder or file name selects it for tagging. The chevron changes expansion only. Arrow keys navigate rows and open or close branches. Enter selects the focused row. [W3C tree view keyboard pattern](https://www.w3.org/WAI/ARIA/apg/patterns/treeview/)
- Selecting a row loads the item's tags and fills the path field. Enter in the path field resolves an absolute path or a path relative to the opened archive. **Browse** offers the current native file and folder pickers and fills the same field when a selection succeeds.
- A valid selection from the path field or native picker expands the selected item's ancestors and scrolls the tree to the highlighted row. Canceling Browse or entering a missing, inaccessible, or out-of-scope path preserves the current selection and its tag controls. Show path errors beside the field and leave the entered text available to fix.
- Remember expanded branches while the user tags nearby items. Collapsing a selected item's ancestor leaves the tagging panel on that item. Reopening the branch reveals its highlight. Changing archives clears the current selection and starts a fresh tree. Discard late results that belong to the previous scope or an older selection request.

## Large directories

The tree gets a height-limited scroll area above the tag controls. Rust lists the immediate children of a directory when its branch is expanded. Collapsed descendants do not contribute rows or trigger their own listing requests. Browsing and expanding do not add items to the tag catalog. Show directories before files with a stable name order. Use a single line for rows and keep the full path visible through selection.

Bound the number of rendered rows even when one folder contains thousands of files. Prefer rendering the visible rows plus a small buffer so users can scroll through the full folder. Opening a wide folder should keep the tree within its scroll area and leave the rest of the app usable. Show separate loading, empty, and unavailable states within the branch. Revalidate paths before selecting them so stale entries produce a recoverable error.

## Implementation boundary

Retain Svelte, Tauri, and Rust. Reuse the existing catalog selection and tag operations when the tree, path field, or native picker commits an item. Resolve and validate paths in Rust, exclude junctions and symbolic links from the tree, and reject traversal outside the opened archive. Keep native path spelling intact in labels and path values. Direct tags, recursive apply, and recovery fingerprints continue to work for selections from all three routes.

Start by evaluating the installed **Skeleton Tree View** for expansion, asynchronous child loading, selection, and keyboard behavior. Verify that it can keep keyboard focus, accessible row positions, and selection reveal intact when the row list is windowed. If it needs a separate virtual scrolling layer, evaluate **TanStack Virtual for Svelte**. Select the combination that passes the large-folder and keyboard checks. [Skeleton Tree View](https://www.skeleton.dev/docs/svelte/framework-components/tree-view) · [TanStack Svelte Virtual](https://tanstack.com/virtual/latest/docs/framework/svelte/svelte-virtual)

This is a single-item picker. Bulk selection, thumbnails, file previews, and source file management are outside this version.

## Acceptance and verification

| Check | Expected result |
| --- | --- |
| Expand and collapse | Open one branch, select a nested item, collapse its ancestor, and reopen it. The selected item's tags stay visible and its highlight returns. Arrow keys and chevrons can expand and collapse folders independently of selection. |
| Synchronized selection | Click a row and confirm the path and tags update. Paste a mixed-language path to a deep item or pick it with Browse. Confirm its ancestors open, the row scrolls into view, and the same item is selected for tagging. |
| Scope and errors | Verify an out-of-scope path, missing file, inaccessible directory, and junction. Cancel the native picker and switch archives during a listing request. The last valid selection survives errors within its scope, and the old tree cannot reappear under a new scope. |
| Large folder | Use a fixture with 10,000 photo filenames in one directory. Verify that expanding it mounts no more than 200 tree rows at a time in the normal window, that scrolling or path reveal can reach the final file, and that the tag controls stay in reach. Check the wide and stacked layouts. |
| Tagging parity | Select the opened folder, a nested folder, and a file via the supported routes. Confirm that direct tagging, recursive apply, and saving a file fingerprint retain their current behavior. |

Use Rust tests for direct-child enumeration, scope validation, stale paths, and paths through reparse points. Check expansion, focus, reveal, and the 10,000-entry fixture in the Windows desktop app. Run `cargo test --manifest-path src-tauri/Cargo.toml --locked`, `npm.cmd run check`, `npm.cmd run lint`, `npm.cmd run format:check`, and `npm.cmd run tauri build -- --debug --no-bundle`.

See the [implementation plan](../tasks/plan.md#archive-item-picker) and [checklist](../tasks/todo.md#archive-item-picker).
