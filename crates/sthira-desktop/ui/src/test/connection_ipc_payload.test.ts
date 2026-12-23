import { beforeEach, describe, expect, it, vi } from 'vitest';
import type { WorkspaceEntity } from '../types/sthira';

const { invoke } = vi.hoisted(() => ({ invoke: vi.fn() }));
vi.mock('@tauri-apps/api/core', () => ({ invoke }));
vi.mock('../api/ipc', () => ({ isTauri: true }));

import { createWorkspaceConnection, getWorkspaceConnections, getWorkspaceEntity } from '../api/connections';

const source: WorkspaceEntity = {
  kind: 'artifact', id: 'source-page', title: 'Source page', type_label: 'Page', project_id: 'project',
};
const target: WorkspaceEntity = {
  kind: 'artifact', id: 'imported-page', title: 'Imported page', type_label: 'Page', project_id: null,
};

beforeEach(() => {
  invoke.mockReset();
  // The native EntityRef uses serde(deny_unknown_fields).
  invoke.mockImplementation((_command: string, args: Record<string, unknown>) => {
    for (const value of Object.values(args)) {
      if (value && typeof value === 'object' && Object.keys(value).some(key => !['kind', 'id'].includes(key))) {
        return Promise.reject(new Error('unknown field in native EntityRef'));
      }
    }
    return Promise.resolve('connection-id');
  });
});

describe('native connection identity payloads', () => {
  it('creates a reference using selected search results without their display metadata', async () => {
    await expect(createWorkspaceConnection(source, target)).resolves.toBe('connection-id');
    expect(invoke).toHaveBeenCalledWith('cmd_create_workspace_connection', {
      source: { kind: 'artifact', id: 'source-page' }, target: { kind: 'artifact', id: 'imported-page' },
    });
    expect(target.title).toBe('Imported page');
  });

  it('opens a selected entity using its stable identity', async () => {
    await getWorkspaceEntity(target);
    expect(invoke).toHaveBeenCalledWith('cmd_get_workspace_entity', { entity: { kind: 'artifact', id: 'imported-page' } });
  });

  it('loads backlinks using the same native identity contract', async () => {
    await getWorkspaceConnections(source);
    expect(invoke).toHaveBeenCalledWith('cmd_get_workspace_connections', { entity: { kind: 'artifact', id: 'source-page' } });
  });
});
