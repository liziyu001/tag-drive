# Spec Delta: Inherited folder tags — V1

Status: implemented. Windows user review pending.

Baseline [catalog, search, and mount capabilities](capability-map.md), [search assistance](search-assistance-capability-map.md), [archive picker](SPEC-archive-item-picker.md), and [Explorer quick tagging](SPEC-explorer-quick-tag.md). The [README](../README.md) covers the later batch and mounted-result workflows.

## Objective

Let users tag a folder once and find its current and future contents by that tag. The catalog stores the folder assignment once. The tag editor, search, and Explorer mount use the same inheritance rules.

## Assignment and removal

- An explicit tag belongs to the selected file or folder. An item's effective tags include its explicit tags and the tags from its actual ancestor folders. Folder tags apply at every depth. Remove the **Recursive apply** button.
- Apply the rule through single and batch assignment in the archive picker and Explorer quick tag, including quick tag from a mounted result. A mixed selection containing a folder and its descendants needs only the folder assignment for that branch. Confirming an already effective tag succeeds without adding a duplicate.
- When a folder receives a tag, save its assignment and remove verified same-tag descendant assignments in a single transaction. Preserve other tags, item records, and recovery data. A stored path alone is insufficient evidence that a descendant still belongs to the folder. Limit verification to relevant catalog candidates and keep the save independent of the total number of files in the subtree.
- Distinguish explicit and inherited tags by color and a visible text legend. Show the source path on inherited tags, including when the source is above the opened scope. Inherited chips are read-only. To remove the assignment, select its source folder in a scope that contains it. Single and batch removal affect only explicit assignments on selected items. A chip can remain as inherited after its explicit assignment is removed. The quick-tag popup shows the same distinction and keeps all chips read-only.
- Moving an item can change its inherited tags. Explicit tags follow existing identity and recovery rules. Reconciliation preserves an explicit tag when a move puts the item under a folder with that same tag. A subsequent deliberate assignment of the tag at the covering folder can prune the verified duplicate. Unavailable or uncertain paths keep their catalog records.

## Catalog and search

- Keep SQLite as the source of truth and store explicit assignments using item IDs. Use a tag-first index on `(tag_id, item_id)` alongside the item-first key. Store zero item or assignment rows solely to represent inherited coverage.
- Keep the current exact tag-name matching, quoting, Boolean operators, and search history. Evaluate tags against the opened folder and its descendants. A valid ancestor assignment above the opened folder can supply inherited tags within scope. Validate its identity before using it and keep search and tag edits scoped to the opened tree. Exclude junctions, symbolic links, and unavailable items under the existing path rules.
- The search universe is the opened source folder and all its available, supported descendants, including untracked and untagged items. A blank query matches that universe. Apply required terms by intersection, satisfy an any-of group by intersecting with the union of its terms, and subtract items carrying any excluded tag. An item with no explicit or inherited tags satisfies every exclusion. Search and mount share this definition.
- Search and mount include only paths whose access can be verified. Skip a folder that cannot be listed. If an independently known in-scope file in that folder can be verified and accessed directly, consider that file on its own and do not infer siblings. Use the normal count or empty result with no special notice for locked paths. A folder tag still covers the inaccessible branch once it becomes accessible. Keep existing assignments while access is unavailable.
- **Example.** Open `Archive`, which contains `Movies` and an untagged, untracked `Loose.txt`. `Movies` has `video`, and it contains `A.mp4` and `B.mp4`. `B.mp4` also has `duplicate`. Blank reports **3 files and 2 folders matched**, including `Archive`. `-duplicate` reports **2 files and 2 folders matched**, including `Loose.txt`. `+video -duplicate` reports **1 file and 1 folder matched** for `A.mp4` and `Movies`.
- When a query has required tags, start from the candidate coverage of a required tag. When it has only any-of terms on the positive side, start from the union of their coverage. Apply all remaining groups within those candidates. A blank or exclusion-only mount can span the full archive, though a subtree whose ancestor supplies an excluded tag can be skipped as a whole.
- Show scoped tag names in the builder and autocomplete without per-tag item counts. **Search** and history **Run** report exact file and folder totals for the available matches and keep the query in history. Count each matching item once. Use **No matches** when both totals are zero. For a blank query, use the archive scan's totals with the same eligibility rules, including the opened folder when it is listable and any independently verified files. Use a fresh scan when an earlier scan may miss changes to the scope. **Mount** evaluates the full result independently. Keep the archive toolbar's scan totals and the quick-tag popup's selected-item count.

## Mounted results

- Enumerate the complete result at mount time and keep its membership, projected paths, and names fixed until unmount. Unmount and mount again to apply source path changes, additions, removals, or tag changes. Opening or refreshing a folder in Explorer uses the existing snapshot. Use the nearest matching ancestor for projection. A folder's match alone is insufficient to include all descendants in a query such as `+video -duplicate`.
- **Example.** Mount `+video` at 10:00, copy `C.mp4` into `Movies` at 10:01, and open mounted `Movies` for the first time at 10:02. `C.mp4` appears after unmounting and mounting again. The mount freezes the listing and reads file bytes from the originals on demand. A listed path can become unreadable if the original is moved, deleted, or replaced. An in-place edit of the same original may change the bytes served.
- Preserve the structural drive root, collision suffixes, read-only access, one active mount, and release on unmount or normal exit. The app never modifies original files or folders through the mount. For quick tagging, the mounted entry supplies its original path and captured filesystem identity, including entries present solely through inheritance. Validate the original and run the regular tag operation against the SQLite catalog. Keep the synthetic root ineligible for tagging. A projected folder quick-tag covers its original source subtree, including descendants hidden by the active query. Make that scope clear in the popup.
- If an original becomes unreachable or its identity changes, return a file access error for that entry or a recoverable error in the quick-tag popup. A failed quick-tag batch saves no assignments and retains its draft. Keep the mount and app running, with unaffected entries available. Keep the frozen listing until remount and leave recovery to the normal catalog flow after remount.

## Success criteria

- Tag a clean folder containing 10,000 files. The save persists a single tag assignment, creates no item records for the descendants, and performs no enumeration of those 10,000 files. An existing verified descendant assignment for the same tag is absorbed. A descendant with an uncertain or stale identity retains its assignment.
- Repeat through archive single and batch selection, Explorer single and batch quick-tag, and quick-tag on a mounted result. A failed batch leaves the catalog unchanged and keeps its draft. Canceling a popup leaves the catalog untouched.
- A newly added file inherits the folder tag. Opening a nested archive receives coverage from its tagged ancestor. Verify the blank and exclusion-only example with both tracked and untracked zero-tag items. Move a file across the inheritance boundary within the opened scope and verify that it remains eligible while its effective tags change.
- With a tag assigned above the opened archive, verify the inherited color, text legend, source path, and lack of a remove control on the inherited chip. Verify the two tag states are distinguishable in Windows contrast themes and without relying on color.
- Verify search and mount with a folder that cannot be listed and an independently known file inside it that can still be read. Include the matching file and omit the folder and undiscovered siblings, with no extra permission message. Make the folder accessible and verify the additional matches on Search and remount.
- Verify exact and quoted names, the shared builder and text draft, IME, autocomplete, history, and empty search feedback. The builder and autocomplete display names without counts. Search and history reruns report separate file and folder totals. Run the blank query, add an untagged file, and rerun it from history. The file total increases by one. Mount the same query and verify that it contains the full eligible archive tree.
- In a disposable Windows archive, mount `+video` and `+video -duplicate`. Verify directory layout, filename collisions, quick tagging from inherited-only and renamed projected entries, read-only playback and seeking, and release of the drive letter on exit. After mounting, add a file to an unopened branch and rename, delete, or replace a listed original outside the app. Verify that Explorer refresh keeps the frozen listing, the stale entry fails to open or tag, other entries still open, and remount reflects the current matches and names. Verify that quick tagging leaves the source filesystem unchanged.

## Verification and boundaries

Use the existing Rust catalog, picker, recovery, and mount tests, the frontend autocomplete tests, and the [Windows smoke fixture](../tasks/windows-smoke.md). Use a separate disposable catalog for the branch. Existing catalog migration and conversion are outside this experiment.

```powershell
cargo test --manifest-path src-tauri/Cargo.toml --locked
node --test src/queryAutocomplete.test.mjs
npm.cmd run check
npm.cmd run lint
npm.cmd run format:check
npm.cmd run tauri build -- --debug --no-bundle
```

- **Always** revalidate original paths and identities before tag writes. Keep source filesystem operations read-only.
- **Ask first** before changing the supported Windows platforms or the scope of source filesystem access.
- **Never** copy source media into a mount or store a descendant assignment solely to represent inheritance.

## Deferred

- A trie or a derived `(tag_id, path)` index. Measure the SQLite lookup before adding another index structure.
- Lazy enumeration from the live source. A future optimization must preserve the mount-time result, including for folders first opened later.
- Recovery of lost source paths inside an active mount. A future design can revisit this behavior.
- Per-item exceptions to inherited tags and existing catalog migration.

## Efficiency checks

Use reasoning about the amount of work, functional unit tests, and user feedback from using the Windows app. A folder save avoids subtree enumeration, a selective query can start from indexed tag assignments, and overlapping candidates are visited once. A blank count or fixed mount can legitimately process the whole accessible archive. Functional unit tests check those behaviors and the user assesses how the app feels in practice.
