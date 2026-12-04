import type { ScopedTag } from './scopedTags.svelte';

type QueryTerm = { start: number; end: number; prefix: string };

function isSeparator(ch: string) {
  return ch === ',' || /\p{White_Space}/u.test(ch);
}

function tagPrefix(name: string) {
  if (!name.startsWith('"')) return name;
  let prefix = '';
  for (let index = 1; index < name.length; index++) {
    const ch = name[index];
    if (ch === '"') break;
    if (ch === '\\' && (name[index + 1] === '\\' || name[index + 1] === '"')) {
      prefix += name[++index];
    } else {
      prefix += ch;
    }
  }
  return prefix;
}

export function queryTermAt(text: string, caret: number): QueryTerm | null {
  // These offsets match Input.selectionStart and String.slice (UTF-16).
  let cursor = 0;
  while (cursor < text.length && cursor <= caret) {
    if (isSeparator(text[cursor])) {
      cursor++;
      continue;
    }
    const start = '+|-'.includes(text[cursor]) ? cursor + 1 : cursor;
    let end = start;
    if (text[end] === '"') {
      end++;
      while (end < text.length) {
        const ch = text[end++];
        if (ch === '"') break;
        if (ch === '\\' && end < text.length) end++;
      }
    }
    while (end < text.length && !isSeparator(text[end])) end++;
    if (caret >= start && caret <= end) {
      return { start, end, prefix: tagPrefix(text.slice(start, caret)) };
    }
    cursor = end;
  }
  return null;
}

export function suggestTags(entries: readonly ScopedTag[], prefix: string) {
  const needle = prefix.toLowerCase();
  const starting: ScopedTag[] = [];
  const containing: ScopedTag[] = [];
  for (const entry of entries) {
    const folded = entry.name.toLowerCase();
    if (folded.startsWith(needle)) {
      starting.push(entry);
      if (starting.length === 8) return starting;
    } else if (containing.length < 8 && folded.includes(needle)) {
      containing.push(entry);
    }
  }
  return [...starting, ...containing].slice(0, 8);
}

export function applyTagSuggestion(
  text: string,
  term: QueryTerm,
  literal: string,
) {
  return {
    text: text.slice(0, term.start) + literal + text.slice(term.end),
    caret: term.start + literal.length,
  };
}
