import { act, fireEvent, render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import { DocumentEditor } from '../components/DocumentEditor';
import { blockAt, changeBlock } from '../editor/blockActions';
import { richEditor } from './editor-helpers';

function setup(content = 'First paragraph\n\nSecond paragraph', disabled = false) {
  const onSlash = vi.fn(), onChange = vi.fn();
  render(<DocumentEditor blockControls content={content} title="QA" objectTypes={[]} disabled={disabled} onChange={onChange} onBlur={vi.fn()} onOpenEntity={vi.fn()} onSlash={onSlash} />);
  const body = screen.getByRole('textbox', { name: 'Document content' });
  return { editor: richEditor(body), body, onSlash, onChange };
}


function pointer(target: HTMLElement | Window, type: string, x: number, y: number) {
  const event = new Event(type, { bubbles: true, cancelable: true });
  Object.defineProperties(event, { pointerId: { value: 7 }, button: { value: 0 }, clientX: { value: x }, clientY: { value: y } });
  fireEvent(target, event);
}
function pointerGeometry(body: HTMLElement) {
  vi.spyOn(body.closest('.document-editor-shell')!, 'getBoundingClientRect').mockReturnValue(new DOMRect(0, 0, 400, 300));
  vi.spyOn(body.children[0], 'getBoundingClientRect').mockReturnValue(new DOMRect(56, 0, 344, 20));
  vi.spyOn(body.children[1], 'getBoundingClientRect').mockReturnValue(new DOMRect(56, 40, 344, 20));
  return screen.getByRole('button', { name: 'Block actions' });
}

describe('Inline document block controls', () => {
  it('opens insertion on an empty block without writing a slash into the page', async () => {
    const { editor, onSlash, onChange } = setup('');
    await userEvent.setup().click(screen.getByRole('button', { name: 'Insert block' }));
    expect(onSlash).toHaveBeenLastCalledWith('', expect.objectContaining({ top: expect.any(Number), left: expect.any(Number) }), true);
    expect(editor.getMarkdown()).toBe('');
    expect(onChange).not.toHaveBeenCalled();
  });

  it('prepares a new block below nonempty content without consuming the original text', async () => {
    const { editor, onSlash } = setup('First paragraph');
    await userEvent.setup().click(screen.getByRole('button', { name: 'Insert block' }));
    expect(editor.state.doc.childCount).toBe(2);
    expect(editor.state.doc.child(0).textContent).toBe('First paragraph');
    expect(editor.state.doc.child(1).textContent).toBe('');
    expect(onSlash).toHaveBeenLastCalledWith('', expect.any(Object), true);
    act(() => { editor.commands.insertContent('New text'); });
    expect(editor.getMarkdown()).toBe('First paragraph\n\nNew text');
  });

  it('moves the active block through the menu and restores exact content with undo', async () => {
    const { editor } = setup();
    await userEvent.setup().click(screen.getByRole('button', { name: 'Block actions' }));
    await userEvent.setup().click(screen.getByRole('menuitem', { name: 'Move down' }));
    expect(editor.getMarkdown()).toBe('Second paragraph\n\nFirst paragraph');
    act(() => { editor.commands.undo(); });
    expect(editor.getMarkdown()).toBe('First paragraph\n\nSecond paragraph');
  });

  it('duplicates a whole block without losing marks or internal references and supports undo', async () => {
    const { editor } = setup('A **bold** [source](sthira://artifact/qa-source)');
    await userEvent.setup().click(screen.getByRole('button', { name: 'Block actions' }));
    await userEvent.setup().click(screen.getByRole('menuitem', { name: 'Duplicate block' }));
    expect(editor.state.doc.childCount).toBe(2);
    expect(editor.state.doc.child(0).eq(editor.state.doc.child(1))).toBe(true);
    act(() => { editor.commands.undo(); });
    expect(editor.state.doc.childCount).toBe(1);
    expect(editor.getMarkdown()).toContain('**bold** [source](sthira://artifact/qa-source)');
  });

  it('formats only the selected text from the contextual toolbar and supports undo', async () => {
    const { editor } = setup('First paragraph');
    expect(screen.queryByRole('toolbar', { name: 'Text formatting' })).not.toBeInTheDocument();
    act(() => { editor.commands.setTextSelection({ from: 1, to: 6 }); editor.view.focus(); });
    fireEvent.mouseDown(screen.getByRole('button', { name: 'Bold' }));
    fireEvent.click(screen.getByRole('button', { name: 'Bold' }));
    expect(editor.getMarkdown()).toBe('**First** paragraph');
    act(() => { editor.commands.undo(); });
    expect(editor.getMarkdown()).toBe('First paragraph');
  });

  it('keeps readonly documents free of insertion, movement and formatting actions', () => {
    const { editor } = setup('Protected content', true);
    act(() => { editor.commands.setTextSelection({ from: 1, to: 10 }); });
    expect(screen.queryByRole('button', { name: 'Insert block' })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Block actions' })).not.toBeInTheDocument();
    expect(screen.queryByRole('toolbar', { name: 'Text formatting' })).not.toBeInTheDocument();
    expect(editor.getMarkdown()).toBe('Protected content');
  });
  it('deletes the final block into a valid empty document and can undo it', async () => {
    const { editor } = setup('Keep this text');
    await userEvent.setup().click(screen.getByRole('button', { name: 'Block actions' }));
    await userEvent.setup().click(screen.getByRole('menuitem', { name: /Delete block/ }));
    expect(editor.getMarkdown()).toBe('');
    expect(editor.state.doc.firstChild?.type.name).toBe('paragraph');
    act(() => { editor.commands.undo(); });
    expect(editor.getMarkdown()).toBe('Keep this text');
  });

  it('moves a nested list as one block and preserves all its structure', () => {
    const { editor } = setup('- First item\n  - Nested item\n\nFollowing text');
    const list = editor.state.doc.firstChild!;
    act(() => { expect(changeBlock(editor, blockAt(editor, 1), 'down')).toBe(true); });
    expect(editor.state.doc.firstChild?.textContent).toBe('Following text');
    expect(editor.state.doc.lastChild?.eq(list)).toBe(true);
    act(() => { editor.commands.undo(); });
    expect(editor.state.doc.firstChild?.eq(list)).toBe(true);
  });

  it('refuses stale block snapshots after another edit', () => {
    const { editor } = setup();
    const saved = blockAt(editor, 1);
    act(() => { editor.commands.insertContentAt(1, 'New '); });
    const content = editor.getMarkdown();
    act(() => { expect(changeBlock(editor, saved, 'delete')).toBe(false); });
    expect(editor.getMarkdown()).toBe(content);
  });

  it('supports keyboard access to formatting and returns from Escape to writing', () => {
    const { editor, body } = setup('First paragraph');
    act(() => { editor.commands.setTextSelection({ from: 1, to: 6 }); editor.view.focus(); });
    fireEvent.keyDown(body, { key: 'F10', altKey: true });
    expect(screen.getByRole('combobox', { name: 'Text style' })).toHaveFocus();
    fireEvent.keyDown(screen.getByRole('toolbar', { name: 'Text formatting' }), { key: 'Escape' });
    expect(screen.queryByRole('toolbar', { name: 'Text formatting' })).not.toBeInTheDocument();
    expect(body).toHaveFocus();
    expect(editor.getMarkdown()).toBe('First paragraph');
  });

  it('moves a block with a pointer gesture and undo retains its marks', () => {
    const { editor, body } = setup('**First** paragraph\n\nSecond paragraph');
    const grip = pointerGeometry(body);
    pointer(grip, 'pointerdown', 20, 10);
    pointer(window, 'pointermove', 120, 59);
    pointer(window, 'pointerup', 120, 59);
    expect(editor.getMarkdown()).toBe('Second paragraph\n\n**First** paragraph');
    act(() => { editor.commands.undo(); });
    expect(editor.getMarkdown()).toBe('**First** paragraph\n\nSecond paragraph');
  });

  it('rejects a pointer drag after the document changes', () => {
    const { editor, body } = setup();
    const grip = pointerGeometry(body);
    pointer(grip, 'pointerdown', 20, 10);
    pointer(window, 'pointermove', 120, 59);
    act(() => { editor.commands.insertContentAt(1, 'Changed '); });
    const before = editor.getMarkdown();
    pointer(window, 'pointerup', 120, 59);
    expect(editor.getMarkdown()).toBe(before);
  });

  it('cancels pointer movement dropped outside the editor', () => {
    const { editor, body } = setup();
    const grip = pointerGeometry(body);
    pointer(grip, 'pointerdown', 20, 10);
    pointer(window, 'pointermove', 600, 500);
    pointer(window, 'pointerup', 600, 500);
    expect(editor.getMarkdown()).toBe('First paragraph\n\nSecond paragraph');
  });

  it('keeps a small pointer movement as a click that opens block actions', () => {
    const { editor, body } = setup();
    const grip = pointerGeometry(body);
    pointer(grip, 'pointerdown', 20, 10);
    pointer(window, 'pointermove', 21, 11);
    pointer(window, 'pointerup', 21, 11);
    fireEvent.click(grip);
    expect(screen.getByRole('menu', { name: 'Block actions' })).toBeInTheDocument();
    expect(editor.getMarkdown()).toBe('First paragraph\n\nSecond paragraph');
  });

});
