# Spec Delta: Tag query autocomplete — V1

Status: implemented

Source [tag search assistance capability map](search-assistance-capability-map.md) and [graphical query builder](SPEC-graphical-query-builder.md).

## Objective

Help users type exact scoped tag names without interrupting the combined text and graphical search workflow.

## Behavior

- Offer matching tag names for the term at the cursor, including part of a quoted term. Use the loaded scope list so typing does not request a fresh scan or catalog lookup.
- Accepting a suggestion replaces that term's name and preserves its existing operator. A bare term still means **Require all**. Use the same quoting rules as graphical edits. The rest of the draft remains intact, and the resulting valid draft updates the graphical groups through the linkage already verified in checkpoint 2.
- The arrow keys navigate suggestions. **Enter** accepts a highlighted suggestion and leaves searching for a separate action. **Escape** dismisses suggestions and preserves the draft. While an IME is composing, autocomplete does not intercept candidate-selection keys or commit a suggestion.

## Verification

Verify with the linked builder active in `npm.cmd run tauri dev`. Accept a suggestion after each operator, within a quoted term, and in the middle of a multi-term expression. Check that the surrounding terms, cursor, and groups update correctly. Exercise Japanese and Chinese composition, dismissing suggestions, and pressing Enter again to run one Search. Run `node --test src/queryAutocomplete.test.mjs`, `npm.cmd run check`, `npm.cmd run lint`, and `cargo test --manifest-path src-tauri/Cargo.toml --lib tag_search --locked`.
