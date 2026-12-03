# Tag Drive

Tag Drive is a Windows desktop app for tagging an existing archive. The [capability map](spec/capability-map.md) describes tag searches and read-only result drives in File Explorer.

## Prerequisites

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

## Setup and commands

Run from the repository root in PowerShell.

```powershell
npm.cmd ci
npm.cmd run tauri dev
```

Choose **Open directory**, then select a file or folder inside it. **Add tag** acts on the selected item. **Recursive apply** tags a selected folder and its current contents in one operation. To open directly on an archive, build the desktop executable and pass the directory as its first argument, for example `src-tauri\target\debug\tag-drive.exe 'D:\Archive'`.

`npm.cmd run dev` starts a browser preview for frontend-only changes.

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

**Search history** keeps successful queries across restarts. **Run** reevaluates the query in the currently open directory. Choose **Edit**, change the expression, and press **Search** to save it. **Delete** removes only the history entry.

Choose **Mount** on a history entry to reevaluate it in the opened directory and display the results as a read-only drive. **Open in Explorer** opens the drive at its assigned letter. **Unmount** releases it so you can mount another search. The projected layout is fixed until remount.

## Moves and recovery

When you open an archive, run a search, or mount a result, Tag Drive checks the tracked paths in the opened directory. A same-volume rename or move within that directory keeps the item's tags when the filesystem provides a matching ID. Older catalog entries capture IDs the first time Tag Drive finds them at their stored paths after upgrading.

Select a file and choose **Save recovery fingerprint** to enable recovery if a move changes its filesystem ID. Tag Drive streams the file through SHA-256 and checks same-sized files for duplicates. Recovery requires a single untracked candidate at a different path in the same opened directory, with matching bytes and modification time. Open the directory where you saved the fingerprint to run that check. If you edit a file, save its fingerprint again while it's still at a known path.

An unavailable disk or an incomplete scan leaves unconfirmed records in the catalog. Once a check confirms that a source is gone from the opened directory and recovery finds no eligible match, Tag Drive removes its catalog record and tags. Open the common parent directory when searching after a move between subfolders so Tag Drive can look in both places.

## WinFsp development smoke test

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
