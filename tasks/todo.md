# Tag Drive implementation checklist

Use the [verification commands](plan.md#verification-commands) at checkpoints. Suggested file names show scope. Rust tests can live alongside each module; focused filters below identify the planned test groups.

## 1. Prove the WinFsp mount on Windows

- [x] **Deliverable** — A development entry point mounts a fixed tree without requiring the catalog or search UI.
- [x] **Acceptance** — Explorer lists mixed English, Japanese, and Chinese names. Opening a file or reading it from a nonzero offset returns source bytes. Writes, renames, and deletes through the drive fail, and unmount releases the letter.
- [x] **Verify** — Build on Windows and run the mount against a disposable fixture. Open an image, seek in a video, attempt write operations, and compare source bytes and paths afterward.

**Depends on** the existing scaffold. **Medium** — `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/src/lib.rs`, `src-tauri/src/mount/windows.rs`, `src-tauri/examples/mount_smoke.rs`.

## 2. Tag and untag a picked item

- [x] **Deliverable** — Open on a directory, analyze its subtree as the active scope, and provide direct tag controls backed by the local catalog.
- [x] **Acceptance** — Pick or pass an opening directory. Track an in-scope file or folder with zero or more tags, preserving assignments when opening a narrower scope or restarting. Reject an out-of-scope or missing selection. The opened directory and its descendants are the only items affected by the session.
- [x] **Verify** — Run the Rust `catalog` tests against temporary SQLite databases. Open a parent and then a child, verify persistence on the same item, and attempt to tag a sibling from the child scope.

**Depends on** the existing scaffold. **Medium** — `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/src/catalog.rs`, `src-tauri/src/lib.rs`, `src/App.svelte`. Invoke the native picker from Rust to keep the command near the catalog boundary.

## 3. Apply tags recursively on demand

- [x] **Deliverable** — Add **Recursive apply** as a separate folder action.
- [x] **Acceptance** — Apply selected tags to the picked folder and its current nested directories and files. Repeating the action is idempotent. A later addition starts untagged, and an assignment on a descendant can be removed on its own.
- [x] **Verify** — Run the Rust `recursive_apply` tests for a nested tree, a junction, and a failed scan. Try direct and recursive tagging from the same picker and verify a failed walk leaves no partial assignments.

**Depends on** Task 2. **Medium** — `src-tauri/src/catalog.rs`, `src-tauri/src/catalog/recursive.rs`, `src-tauri/src/lib.rs`, `src/App.svelte`. Traversal skips directory links and junctions so an operation stays within the selected tree.

## Checkpoint after Tasks 1 to 3

- [x] The fixed drive works in Explorer. The desktop can open a directory and persist direct and recursive tags within its subtree. Confirm that operations inside a previously scanned subdirectory leave its parent and siblings unaffected. Run the checkpoint commands.

## 4. Evaluate Boolean tag queries

- [x] **Deliverable** — Add a Rust query parser and evaluator for tracked files and folders.
- [x] **Acceptance** — Support all-of, any-of, and exclusion tests against direct tags in the open directory, using the chosen text syntax. Quoted Unicode names round-trip. Invalid input reports an error, and query metacharacters never change the meaning of a tag passed to SQLite.
- [x] **Verify** — Run `tag_search` tests with matching files, empty matching folders, tracked untagged items, quoted tags, and invalid queries.

**Depends on** Task 2. **Small** — `src-tauri/src/tag_search.rs`, `src-tauri/src/lib.rs`.

## 5. Run a query from the desktop

- [x] **Deliverable** — Connect the query field to the Rust evaluator and show the outcome with a match count.
- [x] **Acceptance** — Users can run queries, identify an empty result, and correct invalid input in place. A valid expression is persisted to history after it runs successfully.
- [x] **Verify** — Run the `tag_search` and `search_history` tests, then run matching, empty, and invalid mixed-language searches from Tauri.

**Depends on** Task 4. **Medium** — `src-tauri/src/tag_search.rs`, `src-tauri/src/catalog.rs`, `src-tauri/src/lib.rs`, `src/SearchPanel.svelte`, `src/App.svelte`.

## 6. Revisit queries from history

- [x] **Deliverable** — Add a history list with rerun, edit, and remove actions.
- [x] **Acceptance** — Reopening an entry evaluates its expression against current tags in the opened directory. Editing a query preserves a usable history entry. Removing history leaves source items and assignments intact, and history survives restarting.
- [x] **Verify** — Run `search_history` tests. Rerun a past query after changing a tag, edit its expression, then remove it and restart.

**Depends on** Task 5. **Medium** — `src-tauri/src/tag_search.rs`, `src-tauri/src/lib.rs`, `src/SearchPanel.svelte`, `src/SearchHistory.svelte`.

## Checkpoint after Tasks 4 to 6

- [x] A tag edit changes the next execution of a remembered query. UTF-8 tags round-trip through the desktop, Rust, and the database. Run the checkpoint commands.

## 7. Project the matching hierarchy

- [x] **Deliverable** — Build the drive tree from a list of matched item identities, paths, and kinds.
- [x] **Acceptance** — Always include level-zero root, including for empty and excluding queries. Put each match directly under its nearest matching ancestor, or root if none matches. Keep empty matched folders and skip nonmatching intermediate folders, including shared ancestors.
- [x] **Verify** — Run `mount_projection` tests for the `data/video/films` example, a singleton, empty results, multiple source roots, and mixed-language paths.

**Depends on** Task 4. **Small** — `src-tauri/src/mount/projection.rs`, `src-tauri/src/lib.rs`.

## 8. Resolve mounted name collisions

- [x] **Deliverable** — Allocate unique Windows names after path shortening.
- [x] **Acceptance** — Handle equal names, case-only conflicts, existing suffixed names, and file-versus-folder conflicts. Reordering the same matches produces the same mounted names. Folder renaming carries its projected children with it and source names stay intact.
- [x] **Verify** — Run `mount_names` tests and check conflicting names in Explorer. Every matching entry remains reachable through its allocated name.

**Depends on** Task 7. **Small** — `src-tauri/src/mount/names.rs`, `src-tauri/src/mount/projection.rs`.

## 9. Serve a query snapshot through WinFsp

- [x] **Deliverable** — Serve projected catalog results through the same adapter as the fixed fixture. Keep the mapping alive for the duration of the mount.
- [x] **Acceptance** — Apps can browse and seek in mounted originals. Catalog changes leave mounted entries stable until remount. Missing items and identity mismatches fail safely without opening a replacement as the old item.
- [x] **Verify** — Run the `mount_snapshot` tests. Mount a real query on Windows, change a tag, and compare both mounts. Verify offset reads, missing and replaced sources, and a write attempt.

**Depends on** Tasks 1, 4, and 8. **Medium** — `src-tauri/src/mount/mod.rs`, `src-tauri/src/mount/windows.rs`, `src-tauri/src/lib.rs`, `src-tauri/examples/mount_smoke.rs`.

## Checkpoint after Tasks 7 to 9

- [x] Explorer shows the expected projected tree for live catalog data, and the source remains read-only through the mount. Run the checkpoint commands.

## 10. Control mounts from search history

- [x] **Deliverable** — Connect **Mount**, **Open in Explorer**, and **Unmount** to the history flow.
- [x] **Acceptance** — A selected search opens as a native drive on a free letter. A second mount requires unmounting the first. The UI shows the active letter, reports failures, and cleans up the mount on normal app exit.
- [x] **Verify** — Mount, open Explorer, unmount, and exit with a drive active using the Windows desktop build. Check duplicate mount rejection and exercise mount failures in the state tests.

**Depends on** Tasks 6 and 9. **Medium** — `src-tauri/src/lib.rs`, `src-tauri/src/mount/mod.rs`, `src/SearchHistory.svelte`, `src/SearchPanel.svelte`.

## 11. Reconnect moved items by filesystem identity

- [x] **Deliverable** — Record Windows volume and file IDs where supported and reconcile tracked paths inside the opened directory before serving results.
- [x] **Acceptance** — A same-volume file or folder rename or move retains assignments when the same ID is found inside the open scope. An unrelated replacement at the old path does not receive those tags. Unavailable sources and items outside the open scope retain their records.
- [x] **Verify** — Run the `identity_recovery` tests and exercise a file move, a directory move, same-path replacement, and an offline or inaccessible test root on Windows.

**Depends on** Tasks 2 and 9. **Medium** — `src-tauri/src/catalog.rs`, `src-tauri/src/catalog/identity.rs`, `src-tauri/src/catalog/reconcile.rs`, `src-tauri/src/lib.rs`, `src/App.svelte`.

## 12. Recover or clear unresolved records

- [x] **Deliverable** — Add optional file fingerprints to reconciliation and remove records that are confirmed dangling after supported recovery.
- [x] **Acceptance** — Independently tagged duplicates stay independent. Hash recovery requires a single corroborated candidate. Ambiguous matches never receive transferred tags. Confirmed missing records are cleared after reconciliation, while inaccessible or incompletely checked sources retain their records.
- [x] **Verify** — Run `content_recovery` tests with identical copies, a unique corroborated relocation, an ambiguous relocation, and a locked candidate. The multi-megabyte fixture exercises repeated reads through the fixed-size hash buffer.

**Depends on** Task 11. **Medium** — `src-tauri/Cargo.toml`, `src-tauri/Cargo.lock`, `src-tauri/src/catalog.rs`, `src-tauri/src/catalog/reconcile.rs`, `src-tauri/src/catalog/fingerprint.rs`.

## Checkpoint after Tasks 10 to 12

- [x] One desktop session can tag, search, mount, open, and unmount. Relinking and cleanup distinguish replacements, duplicates, missing files, and unavailable drives. Verified with the checkpoint commands, live WinFsp tests, and the built desktop app.

## 13. Verify the complete Windows workflow

- [x] **Deliverable** — Record a repeatable end-to-end fixture and document the desktop workflow. See the [Windows archive smoke test](windows-smoke.md) and [README](../README.md).
- [x] **Acceptance** — A Windows desktop build can tag mixed-language files and folders, rerun an edited search, mount the projected tree, play and seek in media, and reconnect a renamed item. Names and content hashes of the source fixture match before and after read-only use.
- [x] **Verify** — Run the full checkpoint commands, then exercise the fixture on the built executable with Explorer and FFplay. Check that a new drive mount reflects catalog edits and that no stale drive letter remains after exit.

**Depends on** Tasks 10–12. **Small** — `README.md`, `tasks/windows-smoke.md`.

## Checkpoint after Task 13

- [x] Acceptance checks passed on Windows using the built app. The [smoke test](windows-smoke.md#verification-result) records the result and the [README](../README.md) describes mount and recovery behavior.
