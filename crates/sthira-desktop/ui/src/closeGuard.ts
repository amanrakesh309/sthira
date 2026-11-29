type Invoke = (command: string, args?: Record<string, unknown>) => Promise<unknown>;

/** Native request IDs make delayed save results harmless after another close/quit request. */
export async function confirmCloseAfterSaving(
  requestId: number | undefined,
  save: (() => Promise<boolean>) | null,
  invoke: Invoke,
): Promise<void> {
  try {
    if (!save || await save()) {
      await invoke('cmd_confirm_window_close', requestId === undefined ? undefined : { requestId });
      return;
    }
  } catch {
    // A failed flush or stale confirmation must keep the window open.
  }
  if (requestId !== undefined) {
    await invoke('cmd_cancel_window_close', { requestId }).catch(() => {});
  }
}
