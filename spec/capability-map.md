# Tag Drive capability map

Status: Agreed capability map

Tag Drive is a working name for a personal archive organizer. Give existing files and folders zero or more tags, run a tag query, and return to it later through search history. Browse the matches in Windows File Explorer through a mounted drive. The mounted view opens the originals for reading without copying, moving, renaming, or rewriting them.

| Module ID | Responsibility | Depends on |
| --- | --- | --- |
| `tag-catalog` | Track source files and folders, manage tag definitions, and assign or remove tags on individual items. Support explicit recursive tag application on folders. | — |
| `tag-search` | Evaluate tag queries using AND, OR, and NOT. Remember past queries so users can rerun or edit them and remove entries from history. | `tag-catalog` |
| `mounted-drive` | Mount a tag search as a read-only Windows drive. Present matches in a shortened version of their source hierarchy as normal file and folder entries. | `tag-search` |
| `desktop-controls` | Provide tag editing, a query input, and a Cryptomator-inspired search history with mount, unmount, and open-in-Explorer controls. | `tag-catalog`, `tag-search`, `mounted-drive` |

Build order — `tag-catalog` → `tag-search` → `mounted-drive` → `desktop-controls`.

Follow-up proposal — [scoped tag autocomplete and graphical filtering](search-assistance-capability-map.md).

Follow-up proposal — [archive item picker](SPEC-archive-item-picker.md).

Follow-up proposal — [Explorer quick tagging](SPEC-explorer-quick-tag.md).

## Approved technology stack

| Area | Choice | Responsibility |
| --- | --- | --- |
| Application core | Rust | Owns tag assignments, search history, query evaluation, mounted path layout, and drive lifecycle. |
| Local catalog | SQLite via `rusqlite` | Stores source identities, tag assignments, and past queries in one local database. |
| Windows mount | WinFsp via the Rust `winfsp` crate | Presents a read-only Windows drive. The Rust mount component lists virtual directories and reads file bytes from the originals. |
| Desktop controls | Svelte + TypeScript inside Tauri 2 | Provides tag editing, search history, and mount controls. Uses native file and folder pickers through Tauri. |
| Frontend API | Tauri commands | Calls Rust from the frontend for actions such as applying tags, running a search, mounting, and unmounting. |

Windows File Explorer presents the mounted results. Keep WinFsp-specific code in the mount component so the catalog, query evaluation, and mounted path layout can be tested without mounting a Windows drive.

## Requirements across all modules

- Windows is the first supported platform. File Explorer provides the browsing experience.
- Preserve English, Japanese, and Chinese text across source paths, tag names, tag queries, mounted paths, and the desktop controls. A mixed-script path such as `Archive\日本映画\修復版\Film 01.mkv` should be taggable, findable, and openable from Explorer with its characters intact.
- The drive serves original file bytes on demand. Editing tags or queries and browsing or unmounting a drive leave source files and folders untouched.

## Proposed starting choices

- The desktop app can use a native file picker to select items for tagging. Explorer handles browsing mounted results.

## Confirmed behavior

- Open Tag Drive on a directory by selecting or passing its path. Analyze that directory and its descendants as the active scope. Tagging, search, recursive apply, and reconciliation are scoped to that tree. Opening a previously scanned subdirectory reuses the same catalog records and leaves its parent and siblings outside the operation's scope.
- Searches match tracked items within the active scope, including tracked items with zero tags. Directory analysis discovers the paths available for work. An item joins the searchable catalog when the user adds or tags it, including through recursive apply.
- Files and folders can each have zero or more directly assigned tags. The standard tag and untag actions apply to the selected item. New items receive tags when a user tags them directly or includes them in a recursive apply action.
- A folder's **Recursive apply** action assigns the selected tags to that folder and all files and subfolders present beneath it when the action runs. Each resulting assignment can be removed from its item independently. Searches match the tags assigned to each item.
- Search history remembers expressions so users can revisit them without typing them again. Opening a history entry reruns the query within the currently open directory. A text query is sufficient for the first version. A graphical query picker is deferred.
- Mounting a search takes a snapshot of its matching entries. Changes to tags, folder contents, or the query affect the mounted results on the next mount.
- Choose an available drive letter and allow only one mounted search result at a time. Unmount the current result before mounting another search.
- When files would share a name in the same mounted directory, give the conflicting entries distinct suffixes in the mounted view. Keep the original filenames on disk.
- If a source item disappears after a change outside the app, clear its dangling record when discovered if the app cannot identify the item at its new location.
- One local app database stores tags, source records, and search history. Portable catalog export and import are outside the first version.

## Mounted folder layout

Use the mounted drive root as level zero. Treat the root as having all tags by default and always include it as the structural anchor, even for queries that exclude tags or return zero matches. The root's tags do not affect source items. For each matching file or folder, find its nearest source ancestor folder that also matches the same query. Place the item directly under that ancestor's mounted entry, or directly under the drive root if the item has no matching ancestor. A matching folder remains visible even when it has no matching children.

Each level contains the next matching descendants. Intermediate folders that fail the query are skipped, including when several matches share one of those folders.

```text
Source                                      Mounted
data/ [match]                               E:\
└── video/                                  └── data\
    └── films/                                  ├── A.mkv
        ├── cut a/A.mkv [match]                  └── B.mkv
        └── cut b/B.mkv [match]
```

If only `A.mkv` and `B.mkv` match, both appear directly under `E:\`.

Resolve name collisions within each mounted directory after shortening the paths. Keep every matching item and allocate a distinct mounted name by adding a numeric suffix to collisions. Files and folders are named independently, including external subtitle files. Suffixes apply only to mounted names.

## Catalog identity and recovery

The archive is occasionally reorganized and files are renamed. It contains duplicates that the collector may be unaware of. Tag assignments belong to individual items, so identical files can have different tags.

1. Store each item's last known path for normal access. If an item at that path has a different known filesystem identity, treat it as a replacement and check whether the original moved.
2. Where supported, use the volume and file ID to relink files and directories after a rename or move within the same volume.
3. Use an optional content hash for file recovery when filesystem identity cannot resolve the item. A hash match identifies the bytes. Relink only when the available evidence identifies a single candidate and rules out an existing copy as the match. Reuse the dangling-record rule if recovery fails. Directories use path and filesystem identity.

Treat an offline or inaccessible source as unavailable. Clear a dangling record after the source is reachable and the item is confirmed missing after supported relinking.
