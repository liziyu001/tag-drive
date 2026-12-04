import { invoke } from '@tauri-apps/api/core';

export type ScopedTag = { name: string; count: number; literal: string };
export type TagGroup = 'all' | 'any' | 'none';
export type QueryGroups = Record<TagGroup, string[]>;
export type ScopedTags = {
  entries: ScopedTag[];
  loading: boolean;
  issue: string;
};

export function createScopedTags() {
  const state = $state<ScopedTags>({
    entries: [],
    loading: true,
    issue: '',
  });
  let revision = 0;

  async function refresh() {
    const request = ++revision;
    state.loading = true;
    state.issue = '';
    try {
      const entries = await invoke<ScopedTag[]>('get_scoped_tags');
      if (request === revision) state.entries = entries;
    } catch (error) {
      if (request === revision) state.issue = String(error);
    } finally {
      if (request === revision) state.loading = false;
    }
  }

  return {
    state,
    refresh,
    invalidate: () => {
      revision++;
    },
  };
}
