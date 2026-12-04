# Tag Drive

Tag Drive is a Windows desktop app for tagging an existing archive. The [capability map](spec/capability-map.md) describes tag searches and read-only result drives in File Explorer.

## Use Tag Drive

1. Choose **Open directory** and select your archive. The session covers that folder and its descendants.
2. In **Selected item**, expand folders with their chevrons and select a row to manage its tags. You can also paste an absolute or archive-relative path and press **Enter**, or choose **Browse** to use a Windows picker. Both routes reveal the selected row in the tree. Use **Add tag** for the selected item or **Recursive apply** for a folder and its current contents. Tag later additions separately.
3. Run a tag query and choose **Mount** on its history row. In the mounted-drive strip above the workspace, choose **Open in Explorer**. Open media directly from the drive with your usual player.
4. Choose **Unmount** in the strip when finished. Mount the query again to see changes to tags or layout. Normal app exit releases the drive letter.

The mounted drive keeps matching folders and skips intermediate folders that fail the query. Each match appears under its nearest matching folder, or at the drive root. Colliding names get numeric suffixes in the mount. File reads go to the originals, so availability still depends on the source archive.

In the archive tree, use **Ctrl-click** to add or remove individual rows, or **Shift-click** to select a range of visible rows. The panel shows every tag assigned to at least one selected item. **Add tag** applies a tag to the whole selection, and removing a tag chip clears that assignment across the selection. To return to one item, click a row or select a path with the text field or **Browse**.

## Build prerequisites

- Windows with the Microsoft C++ Build Tools, a Windows SDK, and the WebView2 runtime. See [Tauri's Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows).
- Rust stable through `rustup`, using the Windows MSVC toolchain. `rust-toolchain.toml` selects stable and requests `rustfmt` and Clippy.
- LLVM with `libclang` to compile the WinFsp Rust bindings. On Windows, `winget install --id LLVM.LLVM --exact --source winget` installs it. Open a new terminal after installation. If Cargo still cannot find `libclang.dll`, point `LIBCLANG_PATH` at LLVM's `bin` directory. See the [bindgen prerequisites](https://rust-lang.github.io/rust-bindgen/requirements.html#windows).
- Node.js 24.13 or newer, npm, and Git for Windows. Use `npm.cmd` in PowerShell if it blocks the npm PowerShell shim.
- [WinFsp](https://winfsp.dev/rel/) is the Windows runtime for mounting search results. SQLite is bundled by `rusqlite`.

An existing `libclang.dll` also works with a local Cargo override. In the ignored `.cargo/config.toml`, set `LIBCLANG_PATH` to the directory containing the DLL.

```toml
[env]
LIBCLANG_PATH = { value = ".dev-tools/libclang", relative = true }
```

## Build and run

Run from the repository root in PowerShell.

```powershell
npm.cmd ci
npm.cmd run tauri build -- --debug --no-bundle
.\src-tauri\target\debug\tag-drive.exe
```

Pass a directory as the first argument to open directly on an archive, for example `.\src-tauri\target\debug\tag-drive.exe 'D:\Archive'`. Tag Drive stores tags and search history in its local SQLite catalog.

`npm.cmd run tauri dev` runs the desktop app during development. `npm.cmd run dev` starts the frontend in a browser for layout work.

| Command                                                                                   | Purpose                                                                        |
| ----------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------ |
| `npm.cmd run check`                                                                       | Check Svelte and TypeScript types.                                             |
| `npm.cmd run lint`                                                                        | Lint the frontend and JavaScript configuration with ESLint.                    |
| `npm.cmd run format:check`                                                                | Check frontend formatting with Prettier. Use `npm.cmd run format` to apply it. |
| `cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check`                         | Check Rust formatting.                                                         |
| `cargo clippy --manifest-path src-tauri/Cargo.toml --all-targets --locked -- -D warnings` | Lint Rust.                                                                     |
| `cargo test --manifest-path src-tauri/Cargo.toml --locked`                                | Run Rust tests.                                                                |
| `npm.cmd run tauri build -- --debug --no-bundle`                                          | Build a desktop executable without generating an installer.                    |

`npm ci` also activates the Husky `commit-msg` hook. Commitlint checks Conventional Commits, such as `docs: explain the mount layout`.

## Open an archive from File Explorer

Run this from the repository in PowerShell to add **Open with Tag Drive** to the right-click menu for a single folder.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\scripts\Set-ExplorerIntegration.ps1 -Verb OpenFolder -ExecutablePath .\src-tauri\target\debug\tag-drive.exe
```

The command opens the full workspace with that folder as the active archive. Rerun registration with the new path if you move the executable. Remove this entry with the following command.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\scripts\Set-ExplorerIntegration.ps1 -Verb OpenFolder -Disable
```

## Tag from File Explorer

On Windows 10, run this from the Tag Drive repository in a regular PowerShell window after building the app. This registers the command for your Windows account using the existing executable.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\scripts\Set-ExplorerQuickTag.ps1 -ExecutablePath .\src-tauri\target\debug\tag-drive.exe
```

Select one or more source files or folders, right-click the selection, and choose **Tag with Tag Drive…**. For one item, the popup shows its existing tags as read-only chips. For a group, it shows the number of selected items and one tag field. Press **Enter** to apply the tag or **Esc** to cancel. Existing assignments are skipped. If any selected item fails validation or saving, the batch saves no assignments and the popup keeps your draft.

The popup works with the main app closed and uses the same tag catalog. A selected folder gets the tag directly. Open the main workspace to apply a tag recursively. If quick tagging was already registered, run the registration command again with the updated executable to enable multi-selection.

You can also quick-tag files and folders inside a mounted search result. Tag Drive saves the tag on the original item, including when the mounted name has a collision suffix. The next search sees the change. Remount to refresh the drive. The drive root has no original item, and **Open with Tag Drive** opens source folders.

For a different build or after moving the executable, rerun the command with its new path. Remove the menu entry for your Windows account with this command.

```powershell
powershell.exe -NoProfile -ExecutionPolicy RemoteSigned -File .\scripts\Set-ExplorerQuickTag.ps1 -Disable
```

## Search tags

Open an archive directory and enter a query under **Search tags**. Search includes tracked files and folders in that directory and its descendants. A blank query finds every tracked item in scope, including items with zero tags. Names match tags exactly, including letter case.

| Query                        | Matching items                                            |
| ---------------------------- | --------------------------------------------------------- |
| `film` or `+film`            | Have the `film` tag.                                      |
| `+film,+rare,-duplicate`     | Have both `film` and `rare`, and lack `duplicate`.        |
| `+film \|rare \|remastered`  | Have `film` plus at least one of `rare` and `remastered`. |
| `+"修復版, 珍藏" -duplicate` | Have the single tag `修復版, 珍藏` and lack `duplicate`.  |
| `-duplicate`                 | Lack `duplicate`, including tracked items with no tags.   |

Use spaces or commas between terms. Quote names containing spaces, commas, or query symbols at the start. Inside double quotes, use `\"` for a literal quote and `\\` for a literal backslash. All `|` terms share one any-of group.

Open **Build query** to choose **Require all**, **Match any**, or **Exclude**, then select a tag. The list shows direct tag assignments on searchable items in the opened directory, including its descendants. The numbers count items in that scope. Picking a tag or removing a chip updates the text field. A valid text edit updates the groups.

When suggestions appear in the text field, use the arrow keys to highlight one and **Enter** to accept it. Accepting a suggestion fills only the term at the caret. Press **Enter** again or choose **Search** to run the query. **Escape** dismisses suggestions and keeps the draft.

**Search history** keeps successful queries across restarts. **Run** reevaluates the query in the currently open directory. Open the row's **Actions** menu (…) and choose **Edit**, change the expression, and press **Search** to save it. **Delete** in that menu removes the history entry.

**Mount** reevaluates the history entry in the currently opened directory. You can keep one search mounted at a time.

## Moves and recovery

When you open an archive, run a search, or mount a result, Tag Drive checks the tracked paths in the opened directory. A same-volume rename or move within that directory keeps the item's tags when the filesystem provides a matching ID. Older catalog entries capture IDs the first time Tag Drive finds them at their stored paths after upgrading.

Select a file and choose **Save recovery fingerprint** to enable recovery if a move changes its filesystem ID. Tag Drive streams the file through SHA-256 and checks same-sized files for duplicates. Recovery requires a single untracked candidate at a different path in the same opened directory, with matching bytes and modification time. Open the directory where you saved the fingerprint to run that check. If you edit a file, save its fingerprint again while it's still at a known path.

An unavailable disk or an incomplete scan leaves unconfirmed records in the catalog. Once a check confirms that a source is gone from the opened directory and recovery finds no eligible match, Tag Drive removes its catalog record and tags. Open the common parent directory when searching after a move between subfolders so Tag Drive can look in both places.

## Windows verification

The [Windows archive smoke test](tasks/windows-smoke.md) creates a disposable mixed-language archive and walks through tagging, search history, Explorer, media playback and seeking, and remount after a rename. It includes a 10,000-photo fixture for the item picker.

### WinFsp development probe

The development command mounts either disposable fixture files or a real catalog query on a free drive letter. Press Enter to unmount. The query mount skips nonmatching folders and gives colliding entries numeric suffixes. Its layout stays fixed until remount.

```powershell
cargo run --manifest-path src-tauri/Cargo.toml --example mount_smoke -- 'D:\Fixture\Film 珍藏.mp4' 'D:\Fixture\日本 sample.bmp'

$catalog = Join-Path $env:LOCALAPPDATA 'io.tagdrive.desktop\catalog.sqlite3'
cargo run --manifest-path src-tauri/Cargo.toml --example mount_smoke -- --query $catalog 'D:\Archive' '+film -duplicate'
```

For fixture mode, use files with distinct names. Add `--check` after the Cargo argument separator to compare source and mounted bytes, test offset reads and rejected writes, and unmount automatically. Run the live catalog mount test with `cargo test --manifest-path src-tauri/Cargo.toml --lib mount_snapshot --locked -- --ignored`.

## Project layout

```text
src/                  Svelte interface and TypeScript entry point
src-tauri/            Cargo.toml, Cargo.lock, Tauri configuration and capabilities
src-tauri/src/        Rust desktop entry point and Tauri commands
spec/                 Agreed product capabilities
.husky/               Conventional Commit hook
package.json          Frontend dependencies and development commands
package-lock.json     Locked npm dependency tree
```
