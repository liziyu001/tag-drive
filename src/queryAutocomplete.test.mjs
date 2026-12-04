import assert from 'node:assert/strict';
import { test } from 'node:test';
import {
  applyTagSuggestion,
  queryTermAt,
  suggestTags,
} from './queryAutocomplete.ts';

test('replaces just the tag name after every operator and in a bare term', () => {
  for (const operator of ['', '+', '|', '-']) {
    const query = '+film, ' + operator + 'ra -duplicate';
    const term = queryTermAt(query, query.indexOf('ra') + 2);
    assert.ok(term);
    assert.equal(term.prefix, 'ra');
    const update = applyTagSuggestion(query, term, 'rare');
    assert.equal(update.text, '+film, ' + operator + 'rare -duplicate');
    assert.equal(
      update.text.slice(0, update.caret),
      '+film, ' + operator + 'rare',
    );
  }
});

test('finds a partial quoted tag and decodes escaped quotes and backslashes', () => {
  const query = '+"cut \\"A\\" \\\\ 日本", -duplicate';
  const term = queryTermAt(query, query.indexOf('日') + 1);
  assert.ok(term);
  assert.equal(term.prefix, 'cut "A" \\ 日');
  assert.equal(
    applyTagSuggestion(query, term, '"修復 版"').text,
    '+"修復 版", -duplicate',
  );
  const open = '+"珍';
  assert.equal(queryTermAt(open, open.length)?.prefix, '珍');
});

test('handles operator-only terms, separators, and UTF-16 caret offsets', () => {
  const query = '+film |𠮷珍';
  const caret = '+film |𠮷'.length;
  const term = queryTermAt(query, caret);
  assert.ok(term);
  assert.equal(term.prefix, '𠮷');
  assert.equal(applyTagSuggestion(query, term, '𠮷珍藏').text, '+film |𠮷珍藏');
  assert.equal(queryTermAt('+film, ', 7), null);
  assert.deepEqual(queryTermAt('+film -', 7), { start: 7, end: 7, prefix: '' });
});

test('prefers prefix matches and keeps the scoped spelling and count', () => {
  const entries = [
    { name: 'After Rare', count: 4, literal: '"After Rare"' },
    { name: 'Rare', count: 2, literal: 'Rare' },
    { name: 'rarely', count: 1, literal: 'rarely' },
    { name: '珍藏', count: 3, literal: '珍藏' },
  ];
  assert.deepEqual(suggestTags(entries, 'RA'), [
    entries[1],
    entries[2],
    entries[0],
  ]);
  assert.deepEqual(suggestTags(entries, '珍'), [entries[3]]);
});
