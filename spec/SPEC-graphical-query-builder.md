# Spec Delta: Graphical query builder — V1

Status: implemented

Source [approved interaction and checkpoint order](search-assistance-capability-map.md) and [current search behavior](SPEC-frontend-redesign.md#acceptance-checks).

## Objective

Build any query supported by the current Boolean syntax with labeled controls, then make those controls and the text field two ways to edit the same query.

## Checkpoint 1 — Graphical filter

Choose **Require all**, **Match any**, or **Exclude**, then select a tag from the opened scope. Show the tag in that group's removable chips. The builder can represent the same tag in more than one group, as the parser allows. Generate an expression that preserves exact tag names and uses the existing syntax for spaces, commas, leading operators, quotes, and backslashes.

Review the builder in isolation. A representative fixture must show that requiring `film`, matching either `rare` or `修復版`, and excluding `duplicate` gives the expected results when the generated expression goes through the existing evaluator. Also verify that removing all chips produces the existing blank query. The isolated review can use an expression preview or test harness. The finished app has one Search action.

## Checkpoint 2 — Bidirectional linkage

- Choosing or removing a chip updates the text field. Valid edits in the text field update the groups, as do existing history actions that populate the field. Parsing alone preserves what the user typed. A graphical edit can produce a canonical expression with the same meaning plus the requested change.
- Keep an invalid or unfinished draft intact. Pause graphical editing and explain how to resume. Editing during IME composition leaves the current text and cursor alone. A typed or remembered tag outside the scoped list remains visible in the appropriate group and removable.
- Keep the current explicit **Search** action, match count, history behavior, and mount workflow. Changing a draft through either control does not execute a search or add to history by itself.

## Verification

Review both checkpoints separately in `npm.cmd run tauri dev`. Exercise exact and quoted names, all three groups, overlapping group membership, invalid text, a blank query, history, and switching scope. For linkage, verify that a text → picker → text round trip preserves query semantics and that one Search updates the count and history. Run `npm.cmd run check`, `npm.cmd run lint`, and `cargo test --manifest-path src-tauri/Cargo.toml --locked`.
