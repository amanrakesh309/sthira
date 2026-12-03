import { fireEvent, renderHook } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { useFileDropGuard } from '../hooks/useFileDropGuard';

function drag(type: string, types: string[]) {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperty(event, 'dataTransfer', { value: { types } });
  return event;
}

describe('desktop file drop boundary', () => {
  it('blocks OS file drops before they can replace the page or bypass reviewed import', () => {
    const { unmount } = renderHook(() => useFileDropGuard());
    for (const type of ['dragover', 'drop']) {
      const event = drag(type, ['Files', 'text/uri-list']);
      fireEvent(document.body, event);
      expect(event.defaultPrevented).toBe(true);
    }
    unmount();
    const event = drag('drop', ['Files']);
    fireEvent(document.body, event);
    expect(event.defaultPrevented).toBe(false);
  });

  it('leaves text and internal block drags available to the rich editor', () => {
    renderHook(() => useFileDropGuard());
    for (const types of [[], ['text/plain'], ['application/x-sthira-document-block']]) {
      const event = drag('drop', types);
      fireEvent(document.body, event);
      expect(event.defaultPrevented).toBe(false);
    }
  });
});
