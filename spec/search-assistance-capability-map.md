# Capability Map: Tag search assistance

Status: proposed

Make tags in the opened archive easy to discover and reuse. Keep the [existing tag query rules](capability-map.md#confirmed-behavior) and [desktop search and history workflow](SPEC-frontend-redesign.md#acceptance-checks).

| Module ID | Responsibility | Depends on |
| --- | --- | --- |
| `scoped-tag-list` | Return distinct directly assigned tag names and the number of searchable items with each tag in the opened directory and its descendants. Both controls use this list. | `tag-catalog` |
| `query-autocomplete` | Suggest scoped tags for the term at the cursor. Accepting a suggestion keeps the term's operator, quotes the name as needed, and leaves the rest of the query intact. | `scoped-tag-list`, `tag-search` |
| `graphical-query-builder` | Browse scoped tags and edit the query through labeled groups. Use the same expression for Search, history, and Mount. | `scoped-tag-list`, `tag-search` |

Suggested release order — `scoped-tag-list` → `query-autocomplete` → `graphical-query-builder`. The two controls share the tag list and query rules, and either can ship independently.

## What the tag list represents

An item can be a file or folder, including the opened directory itself. It contributes only its direct assignments and only while it is searchable in the current scope. A tag with three eligible assignments has a count of three. Tags used solely in a parent, sibling, or unavailable item stay out of the list. Refresh on scope changes and changes to catalog assignments or eligibility. Typing filters the returned tags locally. Counts describe the opened scope and stay steady as the draft query changes.

## Recommended interaction

Give the picker three labeled groups — **Require all** (`+`), **Match any** (`|`), and **Exclude** (`-`). Pick a group, then add tags to it. Removing a chip removes that term. This keeps the current operator visible while choosing tags. A per-tag cycle through four states (unused, required, any, excluded) makes users remember the cycle and assumes each tag can only belong to one group. Separate groups can represent valid existing queries such as `+rare |rare |restored` without discarding a term.

Use **one editable query**. Picking a tag updates the search box immediately. Typing a valid query or opening a past search updates the groups. Search still runs when the user chooses **Search** or presses **Enter** after closing suggestions. An incomplete or invalid draft stays in the search box and temporarily pauses graphical editing until it can be parsed. A typed or remembered tag with no assignments in the opened scope can still appear in its group and can be removed there.

| In the picker | In the search box |
| --- | --- |
| Require all → `film` | `+film` |
| Match any → `rare`, `修復版` | `\|rare \|修復版` |
| Exclude → `duplicate` | `-duplicate` |

Together, these match items with `film` and at least one of `rare` or `修復版`, excluding anything tagged `duplicate`. All `|` terms belong to one group, as they do in the current parser. Group counts that update as filters change and nested Boolean expressions are outside this proposal.

## Decisions for review

1. **Picker operators.** Use all three labeled groups (recommended), or start with **Require all** and keep OR and exclusion edits in the search box?
2. **Query linkage.** Keep one bidirectionally linked query (recommended), or give text and graphical search separate drafts?
