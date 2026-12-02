import { createRef } from 'react';
import { act, render, screen, waitFor } from '@testing-library/react';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { EditorImage } from '../components/EditorImage';
import { DocumentEditor, type DocumentEditorHandle } from '../components/DocumentEditor';

const probes: ImageProbe[] = [];
class ImageProbe {
  src = '';
  naturalWidth = 320;
  naturalHeight = 180;
  onload: (() => void) | null = null;
  onerror: (() => void) | null = null;
  constructor() { probes.push(this); }
}
beforeEach(() => {
  probes.length = 0;
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1');
  vi.stubGlobal('Image', ImageProbe);
});
afterEach(() => { vi.unstubAllGlobals(); vi.restoreAllMocks(); });

it('keeps Unicode and image Markdown editable without HTML images in the Linux accessibility tree', async () => {
  const editor = createRef<DocumentEditorHandle>();
  const content = 'Before 队列 – 😀\n\n![Architecture](https://example.com/diagram.png)\n\nAfter image – 😀';
  render(<DocumentEditor ref={editor} content={content} title="" objectTypes={[]} onChange={vi.fn()} onBlur={vi.fn()} onSlash={vi.fn()} onOpenEntity={vi.fn()} />);
  await waitFor(() => expect(probes).toHaveLength(1));
  act(() => probes[0].onload?.());
  expect(screen.getByRole('group', { name: 'Image: Architecture' })).toHaveStyle({ aspectRatio: '320 / 180' });
  expect(screen.getByRole('textbox', { name: 'Document content' }).querySelector('img')).toBeNull();
  act(() => { const e = editor.current!.getEditor()!; e.commands.setTextSelection(e.state.doc.content.size - 1); e.commands.insertContent(' Typed after image.'); });
  const saved = editor.current!.getEditor()!.getMarkdown();
  expect(saved).toContain('Before 队列 – 😀');
  expect(saved).toContain('![Architecture](https://example.com/diagram.png)');
  expect(saved).toContain('After image – 😀 Typed after image.');
});

it('ignores a late image load and preserves the current source dimensions and error state', () => {
  const error = vi.fn();
  const view = render(<EditorImage src="blob:first" alt="First" onError={error} />);
  const lateLoad = probes[0].onload!;
  view.rerender(<EditorImage src="blob:second" alt="Second" onError={error} />);
  act(() => lateLoad());
  expect(screen.queryByRole('group')).not.toBeInTheDocument();
  probes[1].naturalWidth = 2000; probes[1].naturalHeight = 1000;
  act(() => probes[1].onload?.());
  expect(screen.getByRole('group', { name: 'Image: Second' })).toHaveStyle({ width: '1280px', backgroundImage: 'url("blob:second")' });
  act(() => probes[1].onerror?.());
  expect(screen.getByRole('status')).toHaveTextContent('saved reference was kept');
  expect(error).toHaveBeenCalledOnce();
});

it('retains the native image element on other platforms', () => {
  vi.spyOn(navigator, 'userAgent', 'get').mockReturnValue('Mozilla/5.0 (Macintosh) AppleWebKit/605.1');
  render(<EditorImage src="https://example.com/diagram.png" alt="Architecture" />);
  expect(screen.getByRole('img', { name: 'Architecture' })).toHaveAttribute('src', 'https://example.com/diagram.png');
  expect(probes).toHaveLength(0);
});
