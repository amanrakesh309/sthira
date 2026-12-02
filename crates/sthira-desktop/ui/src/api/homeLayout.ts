import { invoke } from '@tauri-apps/api/core';

export type SavedItemTarget =
  | { kind: 'artifact' | 'project'; id: string }
  | { kind: 'projects' | 'pages' };

export type HomeBlock =
  | { kind: 'capture'; id: string }
  | { kind: 'projects'; id: string }
  | { kind: 'recent'; id: string }
  | { kind: 'item'; id: string; target: SavedItemTarget; label: string }
  | { kind: 'object_list'; id: string; type_id: string; label: string; limit: number };

export interface HomeRow {
  id: string;
  hidden?: boolean;
  blocks: HomeBlock[];
}

export interface HomeLayout {
  version: 2;
  title: string;
  description: string;
  rows: HomeRow[];
}

export interface HomeObjectListItem {
  artifact_id: string;
  title: string;
  project_id: string | null;
  meta: string | null;
  updated_at: number;
}

export type HomeBlockView =
  | {
      id: string;
      kind: 'item';
      available: boolean;
      title: string | null;
      type_label: string;
      meta: string | null;
      project_id: string | null;
      is_object: boolean;
      object_icon: string | null;
    }
  | {
      id: string;
      kind: 'object_list';
      available: boolean;
      type_name: string | null;
      object_icon: string | null;
      total_count: number;
      items: HomeObjectListItem[];
    };

export interface HomeLayoutView {
  vault_id: string;
  state: {
    revision: number;
    layout: HomeLayout;
  };
  blocks: HomeBlockView[];
}

export const defaultHomeLayout = (): HomeLayout => ({
  version: 2,
  title: 'Make room to think.',
  description: '',
  rows: [
    { id: 'row-capture', blocks: [{ kind: 'capture', id: 'default-capture' }] },
    { id: 'row-projects', blocks: [{ kind: 'projects', id: 'default-projects' }] },
    { id: 'row-recent', blocks: [{ kind: 'recent', id: 'default-recent' }] },
  ],
});

// Use the native runtime marker here so Home remains usable in browser previews
// without persisting preview layouts in another vault's localStorage namespace.
const native = () => '__TAURI_INTERNALS__' in window;

export const getHomeLayout = async (): Promise<HomeLayoutView> => {
  if (!native()) {
    return {
      vault_id: 'preview',
      state: { revision: 0, layout: defaultHomeLayout() },
      blocks: [],
    };
  }
  const value = await invoke<HomeLayoutView>('cmd_get_home_layout');
  if (
    !value?.state?.layout ||
    value.state.layout.version !== 2 ||
    !Array.isArray(value.state.layout.rows) ||
    !Array.isArray(value.blocks)
  ) {
    throw new Error(
      'The desktop app returned an unavailable Home layout. Retry after reopening the current app.',
    );
  }
  return value;
};

export const saveHomeLayout = async (
  vaultId: string,
  revision: number,
  layout: HomeLayout,
): Promise<HomeLayoutView> => {
  if (!native()) {
    throw new Error(
      'Save Home customization in the Sthira desktop app. Browser preview has not saved this layout.',
    );
  }
  return invoke('cmd_save_home_layout', { vaultId, revision, layout });
};
