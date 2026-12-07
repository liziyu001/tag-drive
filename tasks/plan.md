# Tag Drive implementation plan

Source specification [agreed capability map](../spec/capability-map.md). The [task checklist](todo.md) tracks implementation.

## First usable version

Open Tag Drive on an archive directory, analyze its subtree, and use that directory as the scope for tagging and search. Assign or remove tags on individual items or use one-time recursive apply on a folder. Run a Boolean query and mount its matches as a read-only drive. Search history remembers queries, and remounting evaluates them again in the active scope. Explorer browses the mounted snapshot while Tag Drive keeps the archive and its database separate.

## Architecture

| Capability         | Implementation boundary                                                                                                                                                                                                     |
| ------------------ | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `tag-catalog`      | One versioned SQLite database holds tracked items, their last known paths and available filesystem identities, tags, and assignments. Rust validates paths and applies assignment changes transactionally.                  |
| `tag-search`       | Rust validates queries and matches direct assignments. History stores expressions. Search results carry item identity, path, and kind for both the desktop and mounting.                                                    |
| `mounted-drive`    | A pure Rust projection builds a snapshot of virtual entries. WinFsp serves that snapshot. Its file callbacks open originals read-only and read by offset. Where possible, verify recorded identity before opening a source. |
| `desktop-controls` | Svelte and TypeScript call Tauri commands for tagging, searches, and mounting. The app provides native pickers, history, status, and errors. Explorer handles media browsing.                                               |

Use native Rust path types through filesystem operations. Preserve spelling through storage and display. Use Windows name comparison for mounted collisions and define tag comparison independently. Run filesystem work off the UI thread. Keep the projected tree independent of WinFsp and Tauri so its rules can be tested without a drive. Freeze the mount's entries, names, and source mapping. File bytes are read on demand, so a source changed or removed externally can affect readability before remount.

## Delivery order

1. [Prove mounting, then establish tagging](todo.md#checkpoint-after-tasks-1-to-3). Mount fixed fixtures first to verify the Windows integration. Follow with direct and recursive tagging through the desktop app.
2. [Complete search and history](todo.md#checkpoint-after-tasks-4-to-6). Evaluate queries against stored assignments and make them repeatable in the app.
3. [Project results into a drive](todo.md#checkpoint-after-tasks-7-to-9). Preserve matching ancestors, resolve collisions in the projected tree, and serve it as a read-only snapshot.
4. [Complete the mount workflow and recovery](todo.md#checkpoint-after-tasks-10-to-12). Mount from the desktop, reconnect moved items, and handle stale records safely.
5. [Verify the archive workflow](todo.md#checkpoint-after-task-13) using mixed-language paths, duplicate media, and an archive being reorganized.

## Decisions by checkpoint

- **Checkpoint 1.** Open by native folder picker or launch path. The directory analysis covers the selected subtree, and previously tracked items retain their assignments if the same subtree is opened through a parent or directly. Validate the scope in Rust using path components. Skip directory links and junctions during analysis and recursive apply so operations stay inside the scope. Report inaccessible branches and preserve their records. The fixed WinFsp fixture can prove mounting independently of catalog scope.
- **Search.** Use `+tag` or a bare tag to require it, `-tag` to exclude it, and `|tag` for one any-of group. Quoted names preserve spaces and punctuation. Matching is exact and case-sensitive. A blank query finds all tracked items in the open directory, including records with zero tags. The graphical query picker remains deferred.
- **Mount.** Choose a free drive letter and permit one active mounted search result. Resolve name collisions independently for each entry. Use a repeatable numeric suffix before a file extension and at the end of a folder name.

## Risks and mitigations

| Risk                                                          | Verification or mitigation                                                                                                                                               |
| ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| WinFsp compiles but fails at runtime                          | Mount a fixed mixed-language tree first. Verify runtime discovery, Explorer enumeration, offset reads, and clean unmount on Windows.                                     |
| Paths collide after skipping unmatched ancestors              | Test same-name, case-only, file-versus-folder, and pre-suffixed collisions within each mounted directory.                                                                |
| Unplugging an archive looks like deleting its files           | Reconcile only reachable roots. Preserve records when I/O, permissions, or an incomplete scan prevent confirmation.                                                      |
| A duplicate or replacement receives another file's tags       | Prefer known filesystem identity to a same-path replacement. Require corroborating evidence before relinking a hash match. Test identical bytes at distinct paths.       |
| A player reads while the catalog changes or a source vanishes | Share an immutable mount snapshot with callbacks. Open originals read-only and return filesystem errors for unavailable sources. Validate through an independent player. |

## Verification commands

From the repository root on Windows, run `cargo test --manifest-path src-tauri/Cargo.toml --locked` for Rust changes, with a test-name filter where useful. Start interactive checks with `npm.cmd run tauri dev`. At checkpoints, run the full Rust tests, `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`, `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings`, `npm.cmd run check`, `npm.cmd run lint`, `npm.cmd run format:check`, and `npm.cmd run tauri build -- --debug --no-bundle`.

An increment is done when its acceptance checks pass through its normal entry point and its relevant failure cases are exercised. Use disposable archives for mount tests and compare source contents and names before and after the workflow.

## Frontend redesign

Source specification [frontend redesign](../spec/SPEC-frontend-redesign.md). The [frontend checklist](todo.md#frontend-redesign) continues after the completed Windows workflow.

Begin by proving the proposed component layer in the existing Vite build and Windows WebView2. Put slate, blue, typography, and spacing in shared theme styles. Keep the workspace in Svelte and retain the existing Tauri command calls. Compose the main screen from the archive toolbar, query and history section, selected-item panel, and mount strip.

The archive shell and theme establish the layout. The selected-item panel and query/history redesign then depend on that layout and can be reviewed independently. Mount presentation follows history so the row actions and top strip share one mount state. Browser review covers visual states, reflow, keyboard operation, and error feedback. The built Windows app covers native pickers, IME input, and drive behavior.

| Risk                                                                       | Mitigation                                                                                                                     |
| -------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------ |
| The component layer conflicts with Vite or renders incorrectly in WebView2 | Prove local rendering and package resolution first. Use Svelte and compatible CSS if integration would narrow Windows support. |
| Larger controls crowd the 800 × 600 window                                 | Stack panels, wrap actions, and verify all controls at 125% Windows scaling.                                                   |
| Editing a query or changing scope obscures which drive is mounted          | Preserve the active mount data and display its own scope and expression in the top strip.                                      |
| Restyled forms interfere with keyboard input or IME composition            | Check Enter, Escape, focus return, and Japanese and Chinese composition in the built app.                                      |

The review milestones are the archive shell, the complete tagging and search workspace, and the Windows parity run. No appearance questions remain open.

## Tag search assistance

Source specifications [capability map](../spec/search-assistance-capability-map.md), [scoped tag list](../spec/SPEC-scoped-tag-list.md), [graphical query builder](../spec/SPEC-graphical-query-builder.md), and [autocomplete](../spec/SPEC-query-autocomplete.md). The [implementation checklist](todo.md#tag-search-assistance) continues after the completed frontend redesign.

1. **Graphical filter, Tasks 20–22.** Read the scoped tag list and show it in an isolated builder preview. Verify `+`, `|`, and `-` expressions against the existing Rust evaluator before connecting the picker to the live query field.
2. **Bidirectional linkage, Tasks 23–24.** Parse drafts through the existing Rust query rules. Use `SearchPanel.svelte` as the owner of the shared expression, and route picker edits and text edits through that draft. Review one Search action and the current history and mount flow before adding suggestions.
3. **Autocomplete, Tasks 25–27.** Find the term at the caret and suggest from the loaded tag list. Apply a suggestion as a text edit so the linkage proven at checkpoint 2 handles it. Finish with the Windows archive workflow.

Keep the catalog and parser as the authorities for item eligibility and query semantics. Read the tag list with the same scope bounds and reconciliation state as search. In particular, the existing unavailable-item table is connection-local, so a fresh catalog connection needs reconciliation before it can determine which tags are searchable. Use a shared term formatter for the builder and autocomplete, with expressions tested against the existing parser.

| Risk                                                          | Mitigation                                                                                                                                             |
| ------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------ |
| An older tag list or parse response overwrites current state  | Check the scope and request revision before applying results. Test stale scope and draft responses separately.                                         |
| A partial input or graphical edit changes the query's meaning | Preserve raw text while typing and while it is invalid. Verify literal quoting, tags in multiple groups, and an empty query before linking the picker. |
| Autocomplete intercepts Search or IME keys                    | Verify keyboard behavior with linkage alone first. Add suggestions as a distinct later slice and test that accepting one never submits the form.       |

## Archive item picker

Source specification [archive item picker](../spec/SPEC-archive-item-picker.md). See the [implementation checklist](todo.md#archive-item-picker).

1. **Scoped tree, Tasks 28–29.** Expose direct-child listings under the active archive, then verify expansion, collapse, and keyboard navigation with 10,000 files in one folder. The existing Skeleton Tree View with a bounded row renderer passed the row count, focus, and reveal checks.
2. **Shared selection, Tasks 30–32.** Route tree rows, typed paths, and native Browse through the same Rust selection operation used by tagging. Wire the right pane to the validated selection and reveal its row. Verify cancellation, stale results, and archive changes before the Windows parity run.
3. **Windows parity, Task 33.** Verify the combined picker in the built app in both layouts. Run the archive smoke workflow and record the 10,000-file results.

The Rust session owns the active scope and committed selection. Validate paths before enumeration or selection, including path components that pass through a junction or symbolic link. Keep uncommitted path text, expanded branches, row focus, and scroll position in Svelte. Use the validated path to reveal a row and keep the tag panel tied to the committed item. Send the existing catalog-change notification after successful selection and tag edits so scoped search suggestions keep their current behavior.

| Risk                                                               | Mitigation                                                                                                                                                  |
| ------------------------------------------------------------------ | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Expanding a large folder renders too many rows or hides controls   | Bound the tree viewport and rendered rows. Put a 10,000-file directory in the first checkpoint and exercise its first and last rows.                        |
| A virtual row disappears while it owns keyboard focus              | Verify the tree's focus model and accessible row positions under scrolling. Ensure the focused row can be reached and revealed before moving focus to it.   |
| A stale selection changes which item receives the next tag edit    | Guard both the backend commit and the displayed result against newer selection requests or archive changes. Keep tag operations tied to the validated item. |
| A branch listing contains an item that moved or became unavailable | Validate again at selection time. Preserve the committed item and report a recoverable error near the action.                                               |

## Explorer quick tagging

Source specification [Explorer quick tagging](../spec/SPEC-explorer-quick-tag.md). See the [implementation checklist](todo.md#explorer-quick-tagging).

1. **Standalone quick tag, Tasks 34–35.** Prove the compact window from the Windows executable with a direct `--quick-tag` invocation. Validate the original item at launch and confirm the tag through the shared catalog. Verify the direct launch before registering any Explorer entries.
2. **Read-only tags and Explorer, Tasks 36–38.** Read existing direct tags for the selected item and display them in a bounded region. Register the single-selection menu entry per user, then verify the full workflow on Windows 10.

Parse the launch path as a native Windows argument and keep the quick window's target separate from the main window's archive session. Use the same SQLite catalog and duplicate-safe assignment operation. Read the selected item's tags through a read-only lookup that uses the catalog's path and identity rules. Treat a missing catalog as an empty tag list and defer any catalog initialization or upgrade until confirmation. Keep database work off the UI thread. Leave search and mount refresh on their existing boundaries, with new tags visible on the next search and in mounted results after remount.

| Risk                                                                | Mitigation                                                                                                                                                          |
| ------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Explorer or the app handles the wrong path                          | Quote the executable and selected item separately. Exercise spaces, mixed scripts, and folder paths through the Windows 10 menu. Validate the target again on save. |
| Showing tags creates an item or shows a replaced item's tags        | Use a read-only lookup with identity validation. Test a missing database, an untracked item, and a replacement at a tracked path.                                   |
| A concurrent catalog write interrupts a quick save                  | Use the shared transactional assignment. Verify retries and preserve the draft when a save fails.                                                                   |
| The quick window opens the main UI or uses its scope                | Verify launch and exit with the main app closed and with an unrelated archive open. Use an explicit quick-tag target for reads and writes.                          |
| Enter submits while an IME candidate is being accepted              | Reuse the existing composition guard and verify the keyboard flow with Japanese and Chinese input.                                                                  |
| Registration changes unrelated shell entries or interferes with use | Use Tag Drive's own per-user verb keys. Verify repeat registration, removal, and menu visibility for single versus multiple selections.                             |

## Inherited folder tags

Source [approved delta spec](../spec/SPEC-inherited-folder-tags.md). The [checklist](todo.md#inherited-folder-tags) tracks Tasks 39–46. Use a disposable catalog.

1. **Tagging, Tasks 39–41.** Reason through folder saves, selective searches, and full-archive queries. Put the tag-first index and the shared transactional writer behind the existing archive and Explorer entry points. Make effective tags visible, remove **Recursive apply**, and verify that assigning a folder does no subtree enumeration.
2. **Search, Tasks 42–43.** Give Search and Mount one eligibility and Boolean evaluation contract. Use indexed positive-tag candidates when possible. Keep fallbacks for blank and exclusion-only queries. Connect the desktop totals and scoped tag names to the new semantics.
3. **Mount and user feedback, Tasks 44–46.** Project the full matching set once at mount time. Preserve source path and identity through the mounted quick-tag handoff. Verify permission handling, stale entries, and source integrity. Collect user feedback from trying the workflows on Windows before closing the spec.

| Area           | Implementation decision                                                                                                                                                                                                                                                                                   |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| SQLite writes  | Keep item IDs, explicit assignments, and existing path and identity recovery. Add `(tag_id, item_id)`. Verify same-tag cleanup candidates and validate the full selection before committing a batch.                                                                                                      |
| Tag display    | Expose explicit assignments and inherited source paths to the desktop. An inherited chip has a dedicated color and visible legend text. The assigning folder remains the edit target.                                                                                                                     |
| Permissions    | Keep filesystem discovery and direct validation of independently known file paths distinct. An unlistable directory contributes no folder match and yields no discovered children. Include a known file only after verifying scoped, supported access. Deduplicate it if it is also found by enumeration. |
| Evaluation     | Use one pass over overlapping candidate subtrees. Tally files and folders for Search without keeping a mounted listing in memory. Scoped suggestions use tag names only and keep their existing stale-response protection.                                                                                |
| Mount snapshot | Keep membership and names fixed. Map a mounted name to its original path and identity. A lost source affects its own read or quick-tag operation and never triggers live repair.                                                                                                                          |

### Efficiency checks

Use the design walkthrough to identify what each operation must read or write. Use functional unit tests to check that folder assignment skips descendant enumeration and search avoids duplicate visits to overlapping candidates. Use the Windows app for subjective feedback on whether tagging, search, and mounting feel responsive in the user's archive.
