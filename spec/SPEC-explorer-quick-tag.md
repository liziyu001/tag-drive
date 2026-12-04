# Spec Delta: Explorer quick tagging — V1

Status: implemented

The Windows 10 [Explorer registration guide](../README.md#tag-from-file-explorer) covers the later batch and mounted-result workflows. The original single-item behavior is documented below.

Baseline [catalog and tagging rules](capability-map.md#confirmed-behavior) and [desktop archive picker](SPEC-archive-item-picker.md).

## Objective

Add one direct tag to a file or folder while browsing in Windows 10 File Explorer. The workflow starts and ends in Explorer. It works with Tag Drive closed, uses the normal local SQLite catalog, and does not open or scan an archive.

## Quick tag window

1. Right-click one source file or folder and choose **Tag with Tag Drive…**. A compact window shows the item's name, path, and existing direct tags, and focuses an empty **Tag** field. Show existing tags as small, read-only text chips. Keep the tag list compact when it contains many tags.
2. Enter one tag and press **Enter** or choose **Add tag**. Use the existing catalog rules for tag names and matching. A whitespace-only value cannot be submitted. Preserve normal IME composition for Japanese and Chinese, including when **Enter** commits an IME candidate.
3. Close the window after the tag is saved. An existing assignment counts as success. **Esc**, **Cancel**, or the window close button before submission dismisses the draft without a catalog write. During a save, prevent duplicate submission and wait for the result. On failure, show the error and retain the draft for retry or cancellation.

For a folder, the tag applies to that folder alone. Tagging a source item makes the assignment available the next time the main app searches a directory that contains it. If the main app is already open, its selected item and archive scope stay independent of the quick window. Mounted results pick up the assignment on remount.

## Explorer registration

Use a classic, per-user static shell verb on Windows 10. A reversible PowerShell helper registers or removes only Tag Drive's own entries under `HKCU\Software\Classes\*\shell` and `HKCU\Software\Classes\Directory\shell`. Registration uses the absolute path to an existing Tag Drive executable, works without elevation, and can be rerun after moving the executable. Set `MultiSelectModel` to `Single`. Quote both the executable path and `%1`, and launch the executable directly. [Per-user class registration](https://learn.microsoft.com/en-us/windows/win32/sysinfo/hkey-classes-root-key) · [Shell verb commands](https://learn.microsoft.com/en-us/windows/win32/shell/fa-verbs) · [Single-selection verbs](https://learn.microsoft.com/en-us/windows/win32/shell/how-to-employ-the-verb-selection-model)

The launch contract, with a sample path, is:

```text
"C:\Apps\Tag Drive\tag-drive.exe" --quick-tag "%1"
```

Use the existing Rust/Tauri executable in a mode that opens only the quick-tag window. Parse the supplied target as a native Windows path and reuse the catalog's direct tag operation and source identity rules. Validate the target on launch and again before committing. Reject unsupported targets, including links or junctions, paths in a Tag Drive result mount, and files that are missing or replaced while the popup is open. Reading existing tags must leave the catalog untouched, including when it does not yet exist. Confirming records only the target and the requested assignment.

When an unambiguous Windows file ID identifies a tracked item that moved on the same volume, show its existing tags and reuse its catalog record when the user confirms.

## Acceptance and verification

| Check | Expected result |
| --- | --- |
| Windows 10 menu | With Tag Drive closed, right-click one real file or directory. The standard menu opens the quick window. A multi-selection has no Tag Drive command. Disabling registration removes the entry for the current user. |
| Standalone confirmation | Tag a file from Explorer, then open its parent in the main app and find it by tag. Repeat with a folder and verify its children have no new assignments. Repeat an existing assignment and verify it remains a single assignment. |
| Existing tags | A tracked item displays its current direct tags as read-only chips. An untracked item has no chips and opening its window leaves the catalog untouched. A long list remains contained and the tag input and buttons stay reachable. |
| Cancel and validation | Cancel on a previously untracked item and verify it stays untracked. Blank input cannot be submitted. A missing, replaced, linked, or projected target cannot receive an assignment. A save error keeps the draft available. |
| Mixed-language input | Verify a path containing spaces, English, Japanese, and Chinese. Confirming an IME candidate keeps the popup open. A later Enter submits the complete tag. |
| Main app already running | Open the quick window while another directory is active. Confirm a tag and verify that the current scope and selection in the main window stay in place. |

Use the existing catalog tests and add targeted Rust coverage for the standalone write and target validation. Run `cargo test --manifest-path src-tauri/Cargo.toml --locked`, `npm.cmd run check`, `npm.cmd run lint`, and `npm.cmd run tauri build -- --debug --no-bundle`. Use the resulting executable with a disposable directory to verify both the launch mode and the actual Explorer menu on Windows 10.

## Deferred

Tag suggestions, tag removal, bulk selection, and recursive tagging from Explorer are deferred. If batch tagging is added later, its popup will show the selected item count and omit existing tags. This version uses manual per-user registration. Installer changes and Windows 11 primary-menu integration are outside the release criteria.

## Open questions

None. Use one tag per invocation and explicit per-user registration. See the [implementation plan](../tasks/plan.md#explorer-quick-tagging) and [task checklist](../tasks/todo.md#explorer-quick-tagging).
