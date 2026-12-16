import { act, render, screen, waitFor } from '@testing-library/react';
import { expect, it, vi } from 'vitest';
import { GraphView } from '../views/GraphView';

vi.mock('../api/ipc', () => ({
  getKnowledgeGraph: async () => ({ nodes: [
    { id: 'project', label: 'Sample project', kind: 'project' },
    { id: 'page', label: 'Sample page', kind: 'artifact' },
  ], edges: [{ source: 'page', target: 'project', relationship: 'belongs_to' }] }),
  listObjectTypes: async () => [],
}));

it('repaints canvas colors for a palette change without moving the graph', async () => {
  const root = document.documentElement;
  const originalPalette = root.getAttribute('data-palette');
  const originals = ['canvas', 'surface', 'text', 'primary'].map(name => [name, root.style.getPropertyValue(`--sthira-${name}`)] as const);
  root.style.setProperty('--sthira-canvas', '#eef3f8');
  root.style.setProperty('--sthira-surface', '#ffffff');
  root.style.setProperty('--sthira-text', '#1c2733');
  root.style.setProperty('--sthira-primary', '#2563b8');
  root.setAttribute('data-palette', 'sky');
  const frames = new Map<number, FrameRequestCallback>();
  let frameId = 0;
  const request = vi.spyOn(window, 'requestAnimationFrame').mockImplementation(callback => {
    frames.set(++frameId, callback);
    return frameId;
  });
  const cancel = vi.spyOn(window, 'cancelAnimationFrame').mockImplementation(id => { frames.delete(id); });
  const backgrounds: unknown[] = [];
  const labels: Array<[string, number, number, unknown]> = [];
  const originalContext = HTMLCanvasElement.prototype.getContext as (this: HTMLCanvasElement, kind: '2d') => CanvasRenderingContext2D | null;
  const context = vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockImplementation(function (this: HTMLCanvasElement) {
    const original = originalContext.call(this, '2d');
    if (!original || this.dataset.testid !== 'graph-canvas') return original;
    return Object.assign(original, {
      fillRect(this: CanvasRenderingContext2D) { backgrounds.push(this.fillStyle); },
      fillText(this: CanvasRenderingContext2D, text: string, x: number, y: number) { labels.push([text, x, y, this.fillStyle]); },
    });
  });
  const draw = () => act(() => {
    const pending = [...frames.values()]; frames.clear();
    pending.forEach(callback => callback(0));
  });
  const view = render(<GraphView onOpenProject={vi.fn()} onOpenArtifact={vi.fn()} onBack={vi.fn()} />);
  try {
    // The count can commit before the layout effect has populated canvas nodes.
    // Wait for the painted label as well; keep the color and geometry assertions below.
    await waitFor(() => {
      draw();
      expect(screen.getByTestId('graph-node-count')).toHaveTextContent('2');
      expect(labels.some(([text]) => text === 'Sample page')).toBe(true);
    });
    draw();
    expect(backgrounds.at(-1)).toBe('#eef3f8');
    const initialLabel = labels.filter(([text]) => text === 'Sample page').at(-1);
    expect(initialLabel).toBeDefined();
    const [, initialX, initialY] = initialLabel!;
    backgrounds.length = 0;
    labels.length = 0;
    await act(async () => {
      root.style.setProperty('--sthira-canvas', '#fff8fb');
      root.style.setProperty('--sthira-text', '#3b2533');
      root.setAttribute('data-palette', 'sakura');
      await Promise.resolve();
    });
    draw();
    expect(backgrounds.at(-1)).toBe('#fff8fb');
    expect(labels.filter(([text]) => text === 'Sample page').at(-1)).toEqual(['Sample page', initialX, initialY, '#3b2533']);
  } finally {
    view.unmount(); context.mockRestore(); request.mockRestore(); cancel.mockRestore();
    for (const [name, value] of originals) {
      if (value) root.style.setProperty(`--sthira-${name}`, value);
      else root.style.removeProperty(`--sthira-${name}`);
    }
    if (originalPalette === null) root.removeAttribute('data-palette');
    else root.setAttribute('data-palette', originalPalette);
  }
});
