import { describe, expect, it, vi } from 'vitest';
import { confirmCloseAfterSaving } from '../closeGuard';

describe('save-before-close native handshake', () => {
  it('confirms only after the current draft flush succeeds', async () => {
    let saved!: (ok: boolean) => void;
    const invoke = vi.fn(async () => undefined);
    const closing = confirmCloseAfterSaving(4, () => new Promise(resolve => { saved = resolve; }), invoke);
    expect(invoke).not.toHaveBeenCalled();
    saved(true);
    await closing;
    expect(invoke).toHaveBeenCalledExactlyOnceWith('cmd_confirm_window_close', { requestId: 4 });
  });
  it.each(['refused', 'rejected'])('cancels a %s save without confirming exit', async failure => {
    const invoke = vi.fn(async () => undefined);
    await confirmCloseAfterSaving(8, async () => {
      if (failure === 'rejected') throw new Error('Disk full');
      return false;
    }, invoke);
    expect(invoke).toHaveBeenCalledExactlyOnceWith('cmd_cancel_window_close', { requestId: 8 });
  });
  it('keeps IDs attached to out-of-order saves and safely handles native stale rejection', async () => {
    let saved!: (ok: boolean) => void;
    const invoke = vi.fn(async (command: string, args?: Record<string, unknown>) => {
      if (command === 'cmd_confirm_window_close' && args?.requestId === 1) throw new Error('Stale');
    });
    const old = confirmCloseAfterSaving(1, () => new Promise(resolve => { saved = resolve; }), invoke);
    await confirmCloseAfterSaving(2, async () => false, invoke);
    saved(true);
    await old;
    expect(invoke.mock.calls).toEqual([
      ['cmd_cancel_window_close', { requestId: 2 }],
      ['cmd_confirm_window_close', { requestId: 1 }],
      ['cmd_cancel_window_close', { requestId: 1 }],
    ]);
  });
});
