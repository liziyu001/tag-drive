# Spec Delta: Tag Drive frontend redesign — V1

Status: proposed

Baseline: [Tag Drive capability map](spec/capability-map.md#confirmed-behavior) and [Windows archive smoke test](tasks/windows-smoke.md).

## Objective

Give Tag Drive the visual polish of a compact Windows desktop utility. Opening the archive, editing tags, and mounting a past search should each have an obvious place in one workspace. The existing desktop workflows are the acceptance baseline. File Explorer continues to present mounted results.

## Current behavior

The current screen stacks the archive controls, selected item, query form, history, and mount status in one column. It uses mostly default browser controls. Search returns a count, and each remembered query offers **Run**, **Mount**, **Edit**, and **Delete**.

## Proposed workspace

```text
Tag Drive   D:\Archive\日本映画                     [Open directory]
            846 files · 39 folders
Z:\         +珍藏 -duplicate        [Open in Explorer]  [Unmount]
─────────────────────────────────────────────────────────────────
Search tags                             Selected item
[+珍藏 -duplicate        ] [Search]     [Select file] [Select folder]
12 matches · Query help                 [Select opened folder]
                                        Film 01.mkv
Search history                          …\日本映画\修復版\Film 01.mkv
+珍藏 -duplicate  [Run] [Mount] […]    [珍藏 ×] [修復版 ×]
+映画             [Run] [Mount] […]    [Tag name             ] [Add]
                                        [Save recovery fingerprint]
```

- Keep the native Windows title bar. Put the opened path and scan summary in a slim toolbar, with **Open directory** visible from any state. Start around 1040 × 700 logical pixels where the display allows it. At narrower widths, stack the workspace in one scrolling column and move the item panel above the history list.
- Keep search input and history together on wide windows. Use compact horizontal history rows with **Run** and **Mount** in view. Put **Edit** and **Delete** in a keyboard-accessible row menu. Keep editing and cancellation in the query form, with syntax examples available through **Query help**.
- Show the selected item's name, kind, and full path in the side panel. Use removable chips for assigned tags and a labeled input for adding one. Surface **Recursive apply** for folders and **Save recovery fingerprint** for files.
- Give the active mount a dedicated strip below the toolbar. Show the drive letter, expression, source scope, and the two mount actions. Keep the mounted scope visible when the user opens a different directory. Distinguish mounted state with text and an icon as well as color.
- Give each state a clear next action. Before opening an archive, show the directory picker action. During commands, keep feedback beside the relevant section and prevent double submission. Keep errors readable until the next relevant action and distinguish an empty search, empty history, and canceled picker.

## Visual direction

Use one accent, restrained borders, modest 6–8 px corner radii, and flat surfaces. Use the Windows system font with CJK fallback and a monospace style for query expressions. Align labels and controls, give the currently relevant primary action greater weight, and pair icons with labels for primary actions. Follow the Windows light or dark preference. Both appearances use the same layout and pass the same readability checks. Palette and spacing are the two choices below.

## Stack and boundaries

Keep Svelte 5, TypeScript, Vite, and Tauri 2. Use **Skeleton UI with Tailwind CSS 4** as the proposed component layer. Its theme system, buttons, chips, menus, and alerts cover most of this screen. The workspace layout and interaction with Tauri stay in the app's Svelte components. The existing Vite and Svelte versions meet Skeleton's documented minimums. [Skeleton for Vite and Svelte](https://www.skeleton.dev/docs/svelte/get-started/installation/vite-svelte) · [Skeleton fundamentals](https://www.skeleton.dev/docs/svelte/get-started/fundamentals)

I considered shadcn-svelte. Its Vite workflow adds component source to the project. I prefer Skeleton here because its packaged components and theme tokens can supply a consistent look with less local component styling. Verify actual dependency resolution and rendering against the installed Windows WebView2 during the first review build. Tailwind 4 depends on modern browser features. If the integration would narrow existing Windows support, keep the approved design and use compatible CSS with Svelte primitives. [shadcn-svelte for Vite](https://shadcn-svelte.com/docs/installation/vite) · [Tailwind browser compatibility](https://tailwindcss.com/docs/compatibility)

- **Always:** Keep user-facing state in Svelte, filesystem and mount operations behind the existing Tauri commands, and styles, icons, and fonts available offline. Keep full Unicode paths and tags intact, including when an IME is composing text. Use semantic forms, explicit labels, visible focus, and accessible names for icon buttons.
- **Review again if:** A finding would change supported Windows environments or the agreed feature scope. Library selection, component substitutions, and implementation details are delegated.
- **Outside this redesign:** Query syntax, the SQLite catalog, tags and recovery semantics, WinFsp naming and mount rules, and the native picker and Explorer workflow. A graphical query builder and an in-app media browser remain outside this version.

## Acceptance checks

| Area                     | What the new frontend must demonstrate                                                                                                                                                                                                                                                                                                             |
| ------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Archive and tagging      | Open through the native directory picker or startup path. Show path, scan totals, and unreadable paths. Pick a file, a folder, or the opened folder. Add and remove tags, apply a tag recursively to a folder, and save a file fingerprint. A canceled picker leaves the current selection intact.                                                 |
| Search and history       | Run text queries with match counts, an explicit zero-result state, and inline syntax errors. Rerun, edit, cancel an edit, and delete history entries. Reopening an entry evaluates it in the active scope.                                                                                                                                         |
| Mount                    | Mount a history entry as a read-only drive, see the letter, scope, and expression, open Explorer, and unmount. Attempting a second mount preserves the first. Closing the app releases the letter. A catalog change is visible on the next mount.                                                                                                  |
| Layout and accessibility | At 1040 × 700 and 800 × 600, and at 125% Windows scaling, every action is reachable without horizontal scrolling. Check both system appearances and Windows contrast themes. Use the keyboard to reach every action, including the history menu. Verify visible focus, readable text and controls, and accessible loading and error announcements. |
| Mixed-language input     | Tag and query with English, Japanese, and Chinese text. Confirm IME composition can finish before a form submits, long paths remain inspectable, and tags stay readable at narrow widths.                                                                                                                                                          |

The frontend lives under `src/`. Use `npm.cmd run dev` to review visual states, then `npm.cmd run tauri dev` for native interaction. Run `npm.cmd run check`, `npm.cmd run lint`, `npm.cmd run format:check`, `cargo test --manifest-path src-tauri/Cargo.toml --locked`, and `npm.cmd run tauri build -- --debug --no-bundle`. Exercise the built app with the [Windows smoke test](tasks/windows-smoke.md) and the acceptance checks above. Browser review covers layout, keyboard focus, and visual states. The packaged desktop workflow covers picker, catalog, Explorer, and media behavior.

## Roadmap for review

1. **Appearance preview.** Review the toolbar, split layout, history rows, and selected-item panel with realistic mixed-language fixtures at both window sizes. Settle the palette and density before applying them across the app.
2. **Working desktop.** Review the complete archive, tagging, search-history, and mount flows in the Windows app, including empty, loading, and error states.
3. **Windows acceptance.** Walk the parity checklist and replay the Explorer and media smoke test. Finish when the redesign passes the same workflow as the current app.

## Appearance decisions

| Question       | A                                                                                                                                                                                   | B                                                                                                                                                               |
| -------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **1. Palette** | **Slate and blue (recommended).** Cool light gray or blue-black surfaces, with a clear blue action accent. Light example `#F3F6FA` / `#245BB8`. Dark example `#151C28` / `#82AEFF`. | **Warm gray and amber.** Warm white or charcoal surfaces, with an amber action accent. Light example `#F8F5EF` / `#8A4E16`. Dark example `#211D19` / `#F0BC72`. |
| **2. Density** | **Compact utility (recommended).** Approximately 36 px controls and 40 px history rows, with one line per query when space allows.                                                  | **Roomier utility.** Approximately 42 px controls and 48 px history rows, with more space between panels and form rows.                                         |

A reply like **1A, 2B** is enough. The choices affect appearance only. Contrast and keyboard support apply to both.
