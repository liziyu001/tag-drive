import { invoke } from '@tauri-apps/api/core';
import type { QueryGroups, TagGroup } from './scopedTags.svelte';

type DraftStatus = 'ready' | 'checking' | 'invalid' | 'formatting';

const emptyGroups = (): QueryGroups => ({ all: [], any: [], none: [] });

export function createQueryDraft() {
  const state = $state({
    text: '',
    groups: emptyGroups(),
    status: 'ready' as DraftStatus,
    composing: false,
    issue: '',
  });
  let revision = 0;

  async function setText(expression: string) {
    const request = ++revision;
    state.text = expression;
    state.issue = '';
    state.status = 'checking';
    if (state.composing) return;
    if (!expression) {
      state.groups = emptyGroups();
      state.status = 'ready';
      return;
    }
    try {
      const groups = await invoke<QueryGroups>('parse_tag_query', {
        expression,
      });
      if (request === revision) {
        state.groups = groups;
        state.status = 'ready';
      }
    } catch {
      if (request === revision) state.status = 'invalid';
    }
  }

  async function changeGroup(group: TagGroup, name: string, add: boolean) {
    if (state.status !== 'ready' || state.composing) return false;
    const request = ++revision;
    const groups = $state.snapshot(state.groups);
    groups[group] = add
      ? [...groups[group], name]
      : groups[group].filter((tag) => tag !== name);
    state.status = 'formatting';
    state.issue = '';
    try {
      const expression = await invoke<string>('format_tag_query', { groups });
      if (request !== revision) return false;
      state.text = expression;
      state.groups = groups;
      return true;
    } catch (error) {
      if (request === revision) state.issue = String(error);
      return false;
    } finally {
      if (request === revision) state.status = 'ready';
    }
  }

  function startComposition() {
    revision++;
    state.composing = true;
    state.status = 'checking';
  }

  function endComposition(expression: string) {
    state.composing = false;
    return setText(expression);
  }

  return {
    state,
    setText,
    changeGroup,
    startComposition,
    endComposition,
    invalidate: () => {
      revision++;
    },
  };
}
