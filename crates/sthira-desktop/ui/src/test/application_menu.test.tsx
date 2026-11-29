import { act, render } from '@testing-library/react';
import { expect, it, vi, beforeEach } from 'vitest';
import { useApplicationMenu } from '../hooks/useApplicationMenu';
const listen = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/event', () => ({ listen }));
vi.mock('../api/ipc', () => ({ isTauri: true }));
function Harness({ action }: { action: (value: string) => void }) { useApplicationMenu(action); return null; }
beforeEach(() => listen.mockReset());
it('forwards only allowed presentation actions to the latest handler and removes the listener', async () => {
  const stop = vi.fn();
  let emit: (event: { payload: string }) => void = () => {};
  listen.mockImplementation(async (_name, callback) => { emit = callback; return stop; });
  const first = vi.fn(), latest = vi.fn();
  const view = render(<Harness action={first} />);
  await act(async () => {});
  view.rerender(<Harness action={latest} />);
  act(() => emit({ payload: 'documentation' }));
  expect(latest).toHaveBeenCalledWith('documentation');
  expect(first).not.toHaveBeenCalled();
  act(() => emit({ payload: 'sthira-quit' }));
  act(() => emit({ payload: 'cmd_clear_vault' }));
  expect(latest).toHaveBeenCalledTimes(1);
  view.unmount(); expect(stop).toHaveBeenCalledOnce();
  act(() => emit({ payload: 'changelog' }));
  expect(latest).toHaveBeenCalledTimes(1);
});
it('cleans up a subscription that resolves after unmount', async () => {
  const stop = vi.fn(); let finish: (value: () => void) => void = () => {};
  listen.mockReturnValue(new Promise<() => void>(resolve => { finish = resolve; }));
  const view = render(<Harness action={vi.fn()} />); view.unmount();
  await act(async () => finish(stop));
  expect(stop).toHaveBeenCalledOnce();
});
