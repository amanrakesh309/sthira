import { act, render, screen, waitFor } from '@testing-library/react';
import { expect, it } from 'vitest';
import { RichDocumentRenderer } from '../components/RichDocumentRenderer';

it('repaints an available diagram renderer from the palette without changing document text', async () => {
  const root = document.documentElement;
  const originalPalette = root.getAttribute('data-palette');
  const originalCanvas = root.style.getPropertyValue('--sthira-canvas');
  const originalMermaid = Object.getOwnPropertyDescriptor(window, 'mermaid');
  let canvas = '';
  Object.defineProperty(window, 'mermaid', { configurable: true, value: {
    initialize(options: { themeVariables: { background: string } }) { canvas = options.themeVariables.background; },
    async render() { return { svg: `<svg role="img" aria-label="Sample diagram"><rect width="20" height="20" fill="${canvas}"/></svg>` }; },
  } });
  root.style.setProperty('--sthira-canvas', '#f9fbfd');
  root.setAttribute('data-palette', 'sky');
  const view = render(<RichDocumentRenderer content={'A saved sentence.\n\n```mermaid\ngraph TD\nA-->B\n```'} />);
  try {
    await waitFor(() => expect(screen.getByRole('img', { name: 'Sample diagram' }).querySelector('rect')).toHaveAttribute('fill', '#f9fbfd'));
    await act(async () => {
      root.style.setProperty('--sthira-canvas', '#fff8fb');
      root.setAttribute('data-palette', 'sakura');
      await Promise.resolve();
    });
    await waitFor(() => expect(screen.getByRole('img', { name: 'Sample diagram' }).querySelector('rect')).toHaveAttribute('fill', '#fff8fb'));
    expect(screen.getByText('A saved sentence.')).toBeInTheDocument();
  } finally {
    view.unmount();
    if (originalCanvas) root.style.setProperty('--sthira-canvas', originalCanvas);
    else root.style.removeProperty('--sthira-canvas');
    if (originalPalette === null) root.removeAttribute('data-palette');
    else root.setAttribute('data-palette', originalPalette);
    if (originalMermaid) Object.defineProperty(window, 'mermaid', originalMermaid);
    else delete (window as Window & { mermaid?: unknown }).mermaid;
  }
});
