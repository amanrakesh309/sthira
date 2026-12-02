import { afterEach, expect, it, vi } from 'vitest';
import { defaultHomeLayout, getHomeLayout, saveHomeLayout } from '../api/homeLayout';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({ invoke }));

const original = Object.getOwnPropertyDescriptor(window, '__TAURI_INTERNALS__');
afterEach(() => {
  invoke.mockReset();
  if (original) Object.defineProperty(window, '__TAURI_INTERNALS__', original);
  else Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
});

it('keeps browser defaults transient and rejects a pretend saved layout', async () => {
  Reflect.deleteProperty(window, '__TAURI_INTERNALS__');
  const layoutView = await getHomeLayout();
  expect(layoutView.state.revision).toBe(0);
  expect(layoutView.state.layout.version).toBe(2);
  await expect(saveHomeLayout('preview', 0, defaultHomeLayout())).rejects.toThrow('desktop app');
  expect(invoke).not.toHaveBeenCalled();
});

it.each([null, {}, { state: {} }, { state: { layout: { version: 1, rows: [] } }, blocks: [] }])(
  'rejects malformed native layout responses without presenting them as defaults',
  async (value) => {
    Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
    invoke.mockResolvedValue(value);
    await expect(getHomeLayout()).rejects.toThrow('unavailable Home layout');
  },
);

it('passes vault identity and revision with an explicit native save', async () => {
  Object.defineProperty(window, '__TAURI_INTERNALS__', { configurable: true, value: {} });
  const layout = defaultHomeLayout();
  invoke.mockResolvedValue({ vault_id: 'current-vault', state: { revision: 5, layout }, blocks: [] });
  await saveHomeLayout('current-vault', 4, layout);
  expect(invoke).toHaveBeenCalledWith('cmd_save_home_layout', {
    vaultId: 'current-vault',
    revision: 4,
    layout,
  });
});
