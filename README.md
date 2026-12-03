# Tag Drive

Tag Drive is a Windows desktop app for tagging an existing archive and opening search results as a read-only drive in File Explorer. The [capability map](spec/capability-map.md) describes the product. The current desktop scaffold opens an in-memory SQLite database and displays its version in the Svelte window as a development smoke check.

## Prerequisites

- Windows with the Microsoft C++ Build Tools, a Windows SDK, and the WebView2 runtime. See [Tauri's Windows prerequisites](https://v2.tauri.app/start/prerequisites/#windows).
- Rust stable through `rustup`, using the Windows MSVC toolchain. `rust-toolchain.toml` selects stable and requests `rustfmt` and Clippy.
- LLVM with `libclang` to compile the WinFsp Rust bindings. On Windows, `winget install --id LLVM.LLVM --exact --source winget` installs it. Open a new terminal after installation. If Cargo still cannot find `libclang.dll`, point `LIBCLANG_PATH` at LLVM's `bin` directory. See the [bindgen prerequisites](https://rust-lang.github.io/rust-bindgen/requirements.html#windows).
- Node.js 24.13 or newer, npm, and Git for Windows. Use `npm.cmd` in PowerShell if it blocks the npm PowerShell shim.
- [WinFsp](https://winfsp.dev/rel/) is the Windows runtime for mounting drives. The scaffold compiles its Rust bindings and configures delay-loading at build time. The hello-world window opens independently of a running mount. SQLite is bundled by `rusqlite`, so there is no separate SQLite installer.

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

The desktop window should say `Hello from Rust and SQLite …`. `npm.cmd run dev` starts a browser preview for frontend-only changes.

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
