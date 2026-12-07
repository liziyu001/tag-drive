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

## Frontend redesign

Follow the [approved appearance](../spec/SPEC-frontend-redesign.md#visual-direction) and the [frontend plan](plan.md#frontend-redesign).

### 14. Prove the component layer

- [x] **Deliverable** — Integrate the selected component layer and shared theme. Apply it to the live **Open directory** control.
- [x] **Acceptance** — The control renders offline in the built Windows app, opens the native picker, and uses the slate-and-blue palette and roomier sizing in both appearances.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run build`, and `npm.cmd run tauri build -- --debug --no-bundle`. Open the built app and exercise the picker in light and dark Windows modes.

**Depends on** approval of the plan. **Medium** — `package.json`, `package-lock.json`, `vite.config.js`, `src/App.svelte`, and the theme stylesheet.

### 15. Lay out the archive workspace

- [x] **Deliverable** — Show the archive path and scan summary in a toolbar. Give search and the selected item separate columns with a stacked narrow layout.
- [x] **Acceptance** — Open from a launch path or picker. Show scan totals and unreadable paths. Reach every section at 1040 × 700 and 800 × 600, with long paths wrapping and actions visible at 125% Windows scaling.
- [x] **Verify** — Run `npm.cmd run check` and `npm.cmd run tauri dev`. Open the mixed-language fixture and review both window sizes.

**Depends on** Task 14. **Medium** — `src/App.svelte`, the archive toolbar, workspace styles, and window configuration.

### Checkpoint after Tasks 14–15

- [x] Review the palette and roomier controls in the native window. Confirm that the two layouts work and that opening an archive still reaches the existing workflows.

### 16. Restyle item selection and tagging

- [x] **Deliverable** — Put native item selection, removable tag chips, direct tagging, recursive apply, and file fingerprinting in the selected-item panel.
- [x] **Acceptance** — Pick a file, folder, or the opened folder. A canceled picker preserves selection. Tag and untag, apply recursively, and save a file fingerprint with action-specific feedback. Complete Japanese and Chinese IME composition before submitting.
- [x] **Verify** — Run `npm.cmd run check` and exercise file, folder, and cancellation paths in `npm.cmd run tauri dev`.

**Depends on** Task 15. **Medium** — `src/App.svelte`, the selected-item panel, and its styles.

### 17. Restyle search and history

- [x] **Deliverable** — Build the query form, help, and history rows with visible **Run** and **Mount** controls and a keyboard-accessible row menu.
- [x] **Acceptance** — Distinguish counts, zero results, and syntax errors. Rerun, edit, cancel, and delete history entries. Keep focus predictable on open and dismiss, and preserve IME input.
- [x] **Verify** — Run `npm.cmd run check` and `npm.cmd run lint`. Rerun and edit the mixed-language queries in the Windows fixture using the keyboard.

**Depends on** Task 15. **Medium** — `src/SearchPanel.svelte`, `src/SearchHistory.svelte`, and associated styles.

### Checkpoint after Tasks 16–17

- [x] Exercise the full tagging and search flows from the restyled workspace. Review the selected-item panel and history with mixed-language names, a narrow window, and keyboard navigation.

### 18. Put mount status and controls in the toolbar region

- [x] **Deliverable** — Expose the mounted letter, query, and source scope below the archive toolbar, with **Open in Explorer** and **Unmount**.
- [x] **Acceptance** — Mount from history and open Explorer. While mounted, keep the original mount scope visible after switching archives and prevent a second mount. Unmount and mount again from the new scope.
- [x] **Verify** — Run `npm.cmd run check` and `npm.cmd run tauri dev`. Test scope switching, unmount, and normal exit with a drive active.

**Depends on** Tasks 15 and 17. **Medium** — `src/App.svelte`, `src/SearchPanel.svelte`, and the mount status component.

### 19. Verify frontend parity on Windows

- [x] **Deliverable** — Verify the finished UI in the built executable and refresh smoke-test instructions for the new control locations.
- [x] **Acceptance** — Pass the redesign spec and the original Windows fixture, including playback and seeking, shutdown cleanup, both system appearances, Windows contrast themes, and keyboard and IME checks.
- [x] **Verify** — Run the [checkpoint commands](plan.md#verification-commands), both live WinFsp tests, and the [Windows smoke test](windows-smoke.md).

**Depends on** Tasks 16–18. **Small** — `tasks/windows-smoke.md` and `README.md`.

### Checkpoint after Tasks 18–19

- [x] Verify every current feature in the built Windows app. Record the results before marking the redesign implemented.

## Tag search assistance

Follow the [approved design](../spec/search-assistance-capability-map.md#approved-interaction) and the [implementation plan](plan.md#tag-search-assistance).

### 20. Fetch tags for the opened directory

- [x] **Deliverable** — Expose tag names and counts for the current Tauri session scope using the existing SQLite catalog.
- [x] **Acceptance** — Count direct assignments on searchable files and folders, including the opened folder itself. Exclude tags found only outside the scope or on unavailable items. Keep distinct spellings and letter case.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib scoped_tag_list --locked`. Cover sibling scopes, unavailable records, mixed-language names, and removal of the last eligible assignment.

**Depends on** the existing catalog and scope commands. **Medium** — `src-tauri/src/catalog.rs`, catalog tests, and `src-tauri/src/lib.rs`.

### 21. Format graphical tag terms

- [x] **Deliverable** — Format tag terms and expressions from the three groups using the current query grammar.
- [x] **Acceptance** — Keep exact names, preserve a tag in multiple groups, and emit the blank query when all groups are empty. Round-trip spaces, commas, leading operators, quotes, backslashes, and mixed-language names through the existing parser.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib tag_search --locked`. Compare the result sets for a generated expression and its typed equivalent.

**Depends on** the existing query parser and evaluator. **Small** — `src-tauri/src/tag_search.rs` and its tests.

### 22. Preview the graphical filter in isolation

- [x] **Deliverable** — Show the scoped tag list and counts in an isolated picker preview. Let users select **Require all**, **Match any**, or **Exclude**, add tags, and remove chips.
- [x] **Acceptance** — Generate the expected expression for each group, show an empty list separately from an error, and keep selection usable by keyboard. Evaluate the generated expression against the archive fixture before wiring the picker to the text field.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run lint`, and `npm.cmd run tauri dev`. Confirm that requiring `film`, matching either `rare` or `修復版`, and excluding `duplicate` returns the expected items.

**Depends on** Tasks 20 and 21. **Medium** — the picker, scoped-tag-list loader, preview entry point, and any formatter command.

### Checkpoint 1 — Graphical filter

- [x] Review an isolated picker backed by real scoped tags. Compare generated and typed query results for the same fixture before starting linkage.

### 23. Parse drafts for the picker

- [x] **Deliverable** — Expose a side-effect-free draft parser through the existing Tauri command boundary and reuse the formatter from the graphical filter.
- [x] **Acceptance** — Return groups for valid text and a parse error for unfinished or invalid text, using the same parser as Search. Parsing alone leaves history and the catalog untouched.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib tag_search --locked`. Cover valid, invalid, and blank text and round-trip grouped expressions.

**Depends on** checkpoint 1. **Medium** — `src-tauri/src/tag_search.rs`, `src-tauri/src/lib.rs`, and focused parser tests.

### 24. Link the picker to the search field

- [x] **Deliverable** — Use one draft and one Search action. Connect chip changes, text edits, and history actions to that draft. Refresh scoped tags after archive changes, tag mutations, and actions that reconcile the catalog.
- [x] **Acceptance** — Edits reflect in both controls. Preserve typed text during parsing, ignore stale replies, and pause picker edits while the draft is invalid. Keep tags missing from the scoped list visible and removable in a valid draft.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run lint`, and `npm.cmd run tauri dev`. Exercise an invalid draft and recovery, out-of-order responses, a scope switch, picker-to-text-to-picker edits, history, and one explicit Search followed by a mount.

**Depends on** Tasks 22 and 23. **Medium** — `src/SearchPanel.svelte`, the picker and tag-list loader, `src/App.svelte`, and `src/SelectedItem.svelte`.

### Checkpoint 2 — Bidirectional linkage

- [x] Review the live linked search before autocomplete work begins. Confirm that draft edits leave history alone, a single Search runs the shared expression, and history reruns and mounts still work in the active scope.

### 25. Find suggestions for the term at the caret

- [x] **Deliverable** — Identify the edited tag name and filter the loaded scoped list.
- [x] **Acceptance** — Offer suggestions after each operator, for a bare term, and inside a partial quoted term, including in the middle of a query. Handle English, Japanese, and Chinese names without a catalog request per keystroke.
- [x] **Verify** — Run `npm.cmd run check` and `node --test src/queryAutocomplete.test.mjs` for term boundaries, quoting, and caret offsets. Include a Unicode tag containing a supplementary character.

**Depends on** checkpoint 2. **Small** — `src/queryAutocomplete.ts` and `src/queryAutocomplete.test.mjs`.

### 26. Connect suggestions to the shared draft

- [x] **Deliverable** — Show suggestions in the query field and apply the chosen tag through the verified text-to-picker linkage.
- [x] **Acceptance** — Keep the operator and surrounding terms. Arrow keys navigate, Enter accepts the highlighted suggestion without running Search, and Escape dismisses the list. IME candidate selection takes priority.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run lint`, and `npm.cmd run tauri dev`. Accept and dismiss suggestions with the keyboard. Check the resulting text, caret, group, and history after a separate Search.

**Depends on** Task 25. **Medium** — `src/SearchPanel.svelte`, the autocomplete component and helper, and `src/input.ts` if needed.

### 27. Verify the combined search on Windows

- [x] **Deliverable** — Exercise the three stages together in the built desktop app and document how to use the picker and autocomplete.
- [x] **Acceptance** — Pass the scoped-tag, grouping, linkage, keyboard, and IME checks. Rerun and mount a search from history in the current archive.
- [x] **Verify** — Run the [checkpoint commands](plan.md#verification-commands) and the [Windows archive smoke test](windows-smoke.md) with a mixed-language query built through both controls.

**Depends on** Task 26. **Small** — `README.md` and `tasks/windows-smoke.md`.

### Checkpoint 3 — Autocomplete

- [x] Review the combined search in the Windows build. Confirm that suggestions work with the already verified linkage and that accepting a suggestion never starts a search.

## Archive item picker

Follow the [archive item picker spec](../spec/SPEC-archive-item-picker.md) and the [implementation plan](plan.md#archive-item-picker).

### 28. List direct children of a scoped directory

- [x] **Deliverable** — Add a Tauri read command for the opened archive root or one of its directories.
- [x] **Acceptance** — Return regular files and folders with intact names and stable directory-first ordering. Skip links and junctions, reject out-of-scope paths and paths through reparse points, and distinguish an empty directory from a failed read. Listing leaves catalog records untouched.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib archive_picker --locked`. Cover direct children, deep descendants, mixed-language names, missing paths, sibling directories, and junctions.

**Depends on** the existing scope and Tauri session. **Medium** — the archive listing module, its Rust tests, and `src-tauri/src/lib.rs`.

### 29. Prove the bounded, expandable tree

- [x] **Deliverable** — Connect the scoped listing to an isolated tree preview in the right pane. Evaluate the tree and scrolling components with a 10,000-photo folder.
- [x] **Acceptance** — Expand and collapse folders on demand. Navigate with arrow keys and reach the last row without losing focus or rendering more than 200 tree rows at once. Keep the tree inside its scroll area in both layouts.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run lint`, and `npm.cmd run tauri dev`. Count rendered rows at the start, middle, and end of the large branch. Confirm that expanding one branch requests only its immediate children.

**Depends on** Task 28. **Medium** — the tree, its preview and styles, and package files if a virtualizer is needed.

### Checkpoint 1 — Scoped tree

- [x] Review the large-folder preview. Verify that expand, collapse, scroll, and keyboard focus meet the spec before connecting the picker to tagging.

### 30. Route item selection through one backend operation

- [x] **Deliverable** — Share the existing selection operation across tree rows, absolute or archive-relative paths, and native Browse.
- [x] **Acceptance** — Revalidate the path, scope, and identity before committing a selection. Return canonical item information and its tags. Cancellation, invalid paths, and an older request leave the committed item usable.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib archive_picker --locked`. Cover the archive root, nested files and folders, path validation, and a scope or selection change before commit.

**Depends on** Task 28 and checkpoint 1. **Medium** — `src-tauri/src/lib.rs`, the picker module and tests, and shared scope validation.

### 31. Synchronize the tree, path field, and Browse

- [x] **Deliverable** — Replace the standalone picker buttons with the tree, path field, and native Browse control in **Selected item**.
- [x] **Acceptance** — Row clicks and Enter commit an item and fill the path field. A valid pasted path or Browse result expands its ancestors, scrolls its row into view, and loads its tags. Collapsing an ancestor preserves the selected item.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run lint`, and `npm.cmd run tauri dev`. Select the same deeply nested mixed-language file through all three routes. Repeat with a folder.

**Depends on** Tasks 29 and 30. **Medium** — `src/SelectedItem.svelte`, the tree component, the path bar, and picker state.

### 32. Handle picker errors and archive changes

- [x] **Deliverable** — Preserve the current item on recoverable selection errors and reset tree state when the opened archive changes.
- [x] **Acceptance** — Show branch loading, empty, and failure states separately. Keep an invalid path available to edit and preserve the last valid item on Browse cancellation. Ignore late listings or selections from a previous scope.
- [x] **Verify** — Run `npm.cmd run check` and `npm.cmd run tauri dev`. Test invalid paths, a stale row, Browse cancellation, and an archive switch while a branch is loading.

**Depends on** Task 31. **Medium** — `src/App.svelte`, `src/SelectedItem.svelte`, and picker state.

### Checkpoint 2 — Shared selection

- [x] Review the integrated picker. Verify selection in both directions and confirm that direct tags, recursive apply, and file fingerprints act on the committed selection after a collapse, canceled Browse, or failed path entry.

### 33. Verify archive picker parity on Windows

- [x] **Deliverable** — Exercise the finished picker in the built app and document the selection shortcuts and repeatable large-folder fixture.
- [x] **Acceptance** — Pass the spec's wide and stacked layout checks, the 10,000-photo row limit, and the existing tagging, search, and mount workflows.
- [x] **Verify** — Run the [checkpoint commands](plan.md#verification-commands) and the [Windows archive smoke test](windows-smoke.md). Record the rendered row count and confirm that selecting the final photo by path brings its row into view.

**Depends on** checkpoint 2. **Small** — `README.md` and `tasks/windows-smoke.md`.

### Checkpoint 3 — Windows parity

- [x] Review the completed Windows checks before marking the picker implemented.

## Explorer quick tagging

Follow the [Explorer quick-tag spec](../spec/SPEC-explorer-quick-tag.md) and [implementation plan](plan.md#explorer-quick-tagging).

### 34. Open the standalone quick-tag window

- [x] **Deliverable** — Launch a compact Svelte window from `--quick-tag <path>` with the item name, path, focused tag input, and cancellation.
- [x] **Acceptance** — A source file or folder opens the quick window with the main app closed. Cancel closes this window without creating a catalog record or disturbing any main window. Invalid targets, links, junctions, and Tag Drive result paths produce clear errors.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib quick_tag --locked`, `npm.cmd run check`, and the debug build. Launch directly with mixed-language file and folder paths and test **Esc**, **Cancel**, and the close button.

**Depends on** the existing desktop entry point and path validators. **Medium** — `src-tauri/src/lib.rs`, the quick-tag Rust module, `src/App.svelte`, and the quick-tag component.

### 35. Save a direct tag from the quick window

- [x] **Deliverable** — Connect **Enter** and **Add tag** to the existing catalog writer using the validated quick-tag target.
- [x] **Acceptance** — Save exactly one direct assignment and close, including when the assignment already exists. Confirming an IME candidate leaves the popup open. Blank input cannot submit, and a failed save preserves the draft. Recheck identity before saving so a replacement cannot receive the tag.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib quick_tag --locked` and `npm.cmd run check`. Save, repeat, and find the tag in the main app. Cover a folder without tagging its children, a stale target, and a retryable write failure.

**Depends on** Task 34 and the catalog's direct tag operation. **Medium** — quick-tag Rust module and focused tests, the quick-tag component, and catalog code if a shared helper is needed.

### Checkpoint 1 — Standalone quick tag

- [x] Verify the built executable can add, cancel, and retry outside the archive session. Confirm that the regular workspace opens normally and that a second invocation against the same item adds no duplicate.

### 36. Display the selected item's existing tags

- [x] **Deliverable** — Read direct assignments for the quick-tag target and render them as small, read-only chips in a bounded region.
- [x] **Acceptance** — An item with tags shows its own assignments. An untracked item or a missing catalog shows no chips, without creating records or a database. A stale record for a replaced item supplies no tags. Long or numerous tags leave the input and buttons reachable.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib quick_tag --locked` and `npm.cmd run check`. Open and cancel on tracked and untracked fixtures, including one with long Japanese and Chinese tags. Verify both the input focus and the lack of catalog writes.

**Depends on** Tasks 34–35. **Medium** — catalog lookup, quick-tag command and component, and focused tests.

### 37. Register the Windows 10 Explorer command

- [x] **Deliverable** — Add a reversible PowerShell helper for the classic per-user **Tag with Tag Drive…** verb.
- [x] **Acceptance** — One file or one filesystem folder shows the command, and a multi-selection omits it. The command launches the chosen executable directly with one correctly quoted path. Rerunning registration updates the executable path, and disabling it removes just the Tag Drive entries.
- [x] **Verify** — On Windows 10, register twice without elevation, right-click paths with spaces and mixed scripts, test multi-selection, disable the verb, and verify the entries are gone.

**Depends on** Tasks 34–35 and the verified launch contract. **Small** — the registration helper and its usage notes.

### 38. Verify the Windows 10 workflow

- [x] **Deliverable** — Document the setup and repeatable Explorer smoke test in the existing Windows guide.
- [x] **Acceptance** — From the Explorer menu, add a tag, cancel a draft, review read-only tags, and find the saved assignment in the main app. Repeat with the main app open on a different archive and verify its scope and selection stay in place.
- [x] **Verify** — Run the [checkpoint commands](plan.md#verification-commands) and the Windows 10 smoke test with a disposable archive. Verify duplicate handling, mixed-language paths and IME behavior, and menu removal. Record which Windows version ran the tests.

**Depends on** Tasks 36–37. **Small** — `tasks/windows-smoke.md` and `README.md`.

### Checkpoint 2 — Explorer quick tag

- [x] Review the Windows 10 results against the spec, including the read-only tag list and the install-free registration flow, before marking quick tagging implemented.

## Inherited folder tags

Follow the [approved delta](../spec/SPEC-inherited-folder-tags.md) and [implementation plan](plan.md#inherited-folder-tags).

### 39. Review the work required by each operation

- [x] **Deliverable** — Walk through the expected work for folder assignment, selective queries, and whole-archive results.
- [x] **Acceptance** — Identify when indexed assignments are enough to locate candidates and when an operation must enumerate files. Translate these cases into functional unit assertions for Tasks 40 and 42.
- [x] **Verify** — Trace a tag save for a 10,000-file folder, a search with a rare required tag, and a blank mount in a mostly untracked archive.

**Depends on** the approved spec. **Small** — design walkthrough.

### 40. Apply inherited folder tags through the shared catalog writer

- [x] **Deliverable** — Add the tag-first index and route archive and source Explorer saves through the same folder-aware assignment logic.
- [x] **Acceptance** — One folder assignment covers a mixed selection and current or future descendants without walking the subtree. Prune only identity-verified duplicate assignments. A failed batch or an unavailable cleanup candidate preserves the required catalog data.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib --locked`. Exercise the 10,000-file save, parent-and-child selection, already-inherited tag, stale cleanup candidate, and rollback cases.

**Depends on** Task 39. **Medium** — catalog, catalog tests, and existing tag command call sites.

### 41. Show inherited tag sources in the tagging UI

- [x] **Deliverable** — Surface effective tags in the archive panel and Explorer popup. Remove the **Recursive apply** control and its old command in the same slice.
- [x] **Acceptance** — Inherited tags show a distinct color, a visible legend, and their source path. They have no remove control. Removing a selected item's explicit assignment can leave an inherited chip. The quick-tag popup stays read-only for displayed tags.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run lint`, and `cargo test --manifest-path src-tauri/Cargo.toml --lib --locked`. Functional checks cover nested scopes and mixed selections. The Windows appearance walkthrough is part of Task 46.

**Depends on** Task 40. **Medium** — selected-item and quick-tag components and their Rust command payloads.

### Checkpoint 1 — Assignment and tag display

- [x] Confirm that archive and source Explorer routes use the same writer, the 10,000-file save performs no subtree enumeration, and inherited tags can be understood without relying on color.

### 42. Evaluate queries against accessible archive items

- [x] **Deliverable** — Add a shared evaluator for the live archive scope and indexed assignment roots, with common eligibility for Search and Mount.
- [x] **Acceptance** — Blank and exclusion-only queries include accessible untracked files. Positive queries use indexed candidates and respect required, any-of, and excluded terms. A locked directory contributes no result, while an independently verified in-scope file can match on its own, without duplicates or inferred siblings.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib --locked`. Cover a tagged ancestor above scope, overlapping candidate roots, mixed Boolean terms, locked directories, and readable known files beneath them.

**Depends on** Task 40. **Medium** — catalog, query evaluator, scope traversal, and focused tests.

### 43. Show separate file and folder totals in Search

- [x] **Deliverable** — Wire Search and Run to the new evaluator. Load scoped tag names for the builder and autocomplete without per-tag totals.
- [x] **Acceptance** — Blank and filtered queries show exact totals for accessible results, with no separate locked-path message. A blank rerun reflects newly added files. History and the builder and autocomplete preserve the query and existing IME behavior.
- [x] **Verify** — Run `npm.cmd run check`, `npm.cmd run lint`, `node --test src/queryAutocomplete.test.mjs`, and `cargo test --manifest-path src-tauri/Cargo.toml --lib --locked`. Compare Search and history Run on the same fixture.

**Depends on** Task 42. **Medium** — search commands, search panel, and scoped tag controls.

### Checkpoint 2 — Search semantics

- [x] Confirm counts against the fixture manifest, including the locked folder and readable known file. Use functional assertions to check that selective queries skip unrelated branches and overlapping candidates are visited once.

### 44. Freeze the accessible matches at mount time

- [x] **Deliverable** — Use the shared evaluator to build the fixed read-only snapshot and retain an original path and identity for each projected source entry.
- [x] **Acceptance** — Full and filtered results preserve nearest matching ancestors and collision suffixes. Keep the mounted root structural. Explorer refresh leaves membership and names fixed. A lost original fails individually while unaffected entries stay usable.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --locked` and mount blank and mixed queries on Windows. Add an item to an unopened branch, replace a listed file, and verify the old snapshot and subsequent remount.

**Depends on** Task 42. **Medium** — mount projection, WinFsp snapshot, and mount tests.

### 45. Quick-tag the verified original from the mount

- [x] **Deliverable** — Resolve the mounted entry to its captured original and pass it to the shared tag writer, including inherited-only results without catalog IDs.
- [x] **Acceptance** — Suffixed names target the right original. A folder popup explains that the tag covers its original subtree. Stale or replaced sources fail with the draft retained and no partial saves. Tag writes affect SQLite only.
- [x] **Verify** — Run `cargo test --manifest-path src-tauri/Cargo.toml --lib quick_tag --locked` and `npm.cmd run check`. Check a projected folder, an inherited-only file, a name collision, and a batch containing one stale target.

**Depends on** Tasks 40, 41, and 44. **Medium** — mount target handoff, quick-tag backend and popup, and focused tests.

### 46. Collect Windows user feedback

- [x] **Deliverable** — Updated the README and smoke test for inherited tags and remount behavior. Built a Windows executable using a separate test catalog.
- [ ] **Acceptance** — Review whether tagging, searching, and mounting feel responsive and behave as expected. Cover the inherited chip legend in light, dark, and Windows contrast appearances, and try read-only playback, seeking, remount behavior, and replacement handling.
- [ ] **Verify** — Run the applicable functional unit tests and review the user's feedback from the [Windows walkthrough](windows-smoke.md).

**Depends on** Tasks 43–45. **Small** — `README.md` and `tasks/windows-smoke.md`.

### Checkpoint 3 — Windows review

- [ ] Review functional test results and the user's experience with the desktop and Explorer workflows before marking the delta implemented.
