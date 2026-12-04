# Spec Delta: Scoped tag list — V1

Status: implemented

Source [tag search assistance capability map](search-assistance-capability-map.md) and [catalog and search rules](capability-map.md#confirmed-behavior).

## Objective

Provide the graphical picker and autocomplete with the same list of tags available in the opened archive. Show how many searchable items have each tag.

## Behavior

- The scope includes the opened directory itself and its descendants. Each searchable file or folder contributes once per direct assignment. Tags assigned exclusively outside the scope, to unavailable items, or to no item are absent.
- Opening or changing scope refreshes the list. Completed tag edits, recursive apply, and reconciliation that changes eligible catalog records refresh it as well. A response from a previous scope cannot populate the current one.
- Counts describe the whole opened scope. Editing a draft query leaves those counts alone. Both controls filter the loaded list locally. An empty scope and a failed load have distinct states.

## Verification

Use the Rust catalog tests in `src-tauri/src/catalog/tests.rs` for the opened root, descendants, siblings, unavailable records, direct assignments, and exact mixed-language names. Verify refresh after removing a tag's last assignment and verify a slow result during a scope change in the desktop UI. Run `cargo test --manifest-path src-tauri/Cargo.toml --locked` and `npm.cmd run check`.
