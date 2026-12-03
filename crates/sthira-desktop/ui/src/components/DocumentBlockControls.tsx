import { createPortal } from 'react-dom';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import type { Editor } from '@tiptap/core';
import { NodeSelection } from '@tiptap/pm/state';
import { Bold, Italic, Strikethrough, Code, Plus, GripVertical, ArrowUp, ArrowDown, Copy, Trash2 } from 'lucide-react';
import { blockAt, changeBlock, documentBlocks, insertBelow, type DocumentBlock } from '../editor/blockActions';
import '../styles/editor-block-controls.css';

type Props = { editor: Editor; disabled?: boolean; onInsert: (position: { top: number; left: number }) => void };
export function DocumentBlockControls({ editor, disabled, onInsert }: Props) {
  const [hasFocus, setHasFocus] = useState(false);
  const [, redraw] = useState(0);
  const [hover, setHover] = useState<number | null>(null);
  const [menu, setMenu] = useState<DocumentBlock | null>(null);
  const [offset, setOffset] = useState(0);
  const [bubble, setBubble] = useState({ top: 0, left: 0 });
  const [menuPosition, setMenuPosition] = useState({ top: 0, left: 0 });
  const [dropOffset, setDropOffset] = useState(0);
  const toolbar = useRef<HTMLDivElement>(null);
  const [dropAt, setDropAt] = useState<number | null>(null);
  const panel = useRef<HTMLDivElement>(null), grip = useRef<HTMLButtonElement>(null);
  const drag = useRef<{ block: DocumentBlock; doc: typeof editor.state.doc; pointerId: number; x: number; y: number; active: boolean; cancelled: boolean } | null>(null);
  const suppressClick = useRef(false);
  const active = blockAt(editor, hover ?? editor.state.selection.from);
  const blocks = documentBlocks(editor);
  const editable = !disabled && editor.isEditable;
  const selected = editable && hasFocus && !editor.state.selection.empty && !(editor.state.selection instanceof NodeSelection) && !!editor.state.doc.textBetween(editor.state.selection.from, editor.state.selection.to).trim();

  useEffect(() => {
    const dom = editor.view.dom;
    const update = ({ transaction }: { transaction?: { docChanged: boolean; selectionSet?: boolean } }) => {
      if (transaction?.docChanged) { setMenu(null); setHover(null); }
      if (transaction?.selectionSet) setHover(null);
      redraw(n => n + 1);
    };
    const focus = () => setHasFocus(!!(dom.closest('.document-editor-shell')?.contains(document.activeElement) || toolbar.current?.contains(document.activeElement)));
    document.addEventListener('focusin', focus);
    const shortcuts = (event: KeyboardEvent) => {
      if (editor.isDestroyed || !editor.isEditable || !editor.view.dom.contains(document.activeElement) || event.isComposing) return;
      if (event.altKey && event.key === 'F10' && !editor.state.selection.empty) { event.preventDefault(); toolbar.current?.querySelector<HTMLElement>('select, button')?.focus(); }
      if (event.altKey && event.shiftKey && event.code === 'KeyB') { event.preventDefault(); grip.current?.focus(); }
    };
    document.addEventListener('keydown', shortcuts);
    editor.on('transaction', update); editor.on('focus', update);
    const moved = () => redraw(n => n + 1);
    const observer = typeof ResizeObserver === 'undefined' ? null : new ResizeObserver(moved);
    observer?.observe(dom);
    window.addEventListener('resize', moved); window.addEventListener('scroll', moved, true);
    const pointer = (event: PointerEvent) => {
      if (menu || drag.current) return;
      const child = Array.from(editor.view.dom.children).find(el => el.contains(event.target as Node));
      if (child) setHover(blockAt(editor, editor.view.posAtDOM(child, 0)).pos);
    };
    dom.addEventListener('pointermove', pointer);
    return () => { document.removeEventListener('focusin', focus); document.removeEventListener('keydown', shortcuts); editor.off('transaction', update); editor.off('focus', update); observer?.disconnect(); window.removeEventListener('resize', moved); window.removeEventListener('scroll', moved, true); dom.removeEventListener('pointermove', pointer); };
  }, [editor, menu]);

  useLayoutEffect(() => {
    if (!editable) return;
    const root = editor.view.dom.closest('.document-editor-shell')?.getBoundingClientRect();
    const dom = editor.view.nodeDOM(active.pos) as HTMLElement | null;
    if (root && dom?.getBoundingClientRect) setOffset(dom.getBoundingClientRect().top - root.top);
    if (menu) {
      const a = grip.current?.getBoundingClientRect();
      if (a) setMenuPosition(old => { const next = { top: Math.max(8, Math.min(a.bottom + 4, window.innerHeight - 230)), left: Math.max(8, Math.min(a.left, window.innerWidth - 248)) }; return old.top === next.top && old.left === next.left ? old : next; });
    }
    if (dropAt !== null && root) {
      const target = blocks.find(b => b.pos === dropAt), last = blocks[blocks.length - 1];
      const item = editor.view.nodeDOM(target?.pos ?? last.pos) as HTMLElement | null;
      if (item) { const rect = item.getBoundingClientRect(); setDropOffset((target ? rect.top : rect.bottom) - root.top); }
    }
    if (selected) {
      const start = editor.view.coordsAtPos(editor.state.selection.from), end = editor.view.coordsAtPos(editor.state.selection.to);
      const width = toolbar.current?.getBoundingClientRect().width || 304;
      const viewportMaxLeft = Math.max(8, window.innerWidth - width - 8);
      const minLeft = Math.min(viewportMaxLeft, Math.max(8, root?.left || 8)), maxLeft = Math.max(minLeft, Math.min(viewportMaxLeft, (root?.right || window.innerWidth) - width));
      const next = { top: Math.max(8, Math.min(start.top, end.top) - 52), left: Math.max(minLeft, Math.min((start.left + end.left - width) / 2, maxLeft)) };
      setBubble(old => old.top === next.top && old.left === next.left ? old : next);
    }
  });

  useEffect(() => {
    if (!menu) return;
    panel.current?.querySelector<HTMLElement>('button:not(:disabled)')?.focus();
    const outside = (event: PointerEvent) => { if (!panel.current?.contains(event.target as Node) && !grip.current?.contains(event.target as Node)) setMenu(null); };
    document.addEventListener('pointerdown', outside);
    return () => document.removeEventListener('pointerdown', outside);
  }, [menu]);

  useEffect(() => {
    const dom = editor.view.dom;
    const destination = (event: PointerEvent) => {
      const bounds = dom.closest('.document-editor-shell')?.getBoundingClientRect();
      if (!bounds || event.clientX < bounds.left || event.clientX > bounds.right || event.clientY < bounds.top || event.clientY > bounds.bottom) return null;
      const children = Array.from(dom.children);
      const child = children.find(el => el.getBoundingClientRect().bottom >= event.clientY) || children[children.length - 1];
      if (!child) return null;
      const block = blockAt(editor, editor.view.posAtDOM(child, 0)), rect = child.getBoundingClientRect();
      return event.clientY < rect.top + rect.height / 2 ? block.pos : block.pos + block.node.nodeSize;
    };
    const move = (event: PointerEvent) => {
      const saved = drag.current;
      if (!saved || saved.pointerId !== event.pointerId || saved.cancelled) return;
      if (!saved.active && Math.hypot(event.clientX - saved.x, event.clientY - saved.y) < 5) return;
      if (!saved.active) setMenu(null);
      saved.active = true; suppressClick.current = true;
      event.preventDefault();
      setDropAt(editable && saved.doc === editor.state.doc ? destination(event) : null);
    };
    const end = (event: PointerEvent) => {
      const saved = drag.current;
      if (!saved || saved.pointerId !== event.pointerId) return;
      drag.current = null; setDropAt(null);
      if (!saved.active || saved.cancelled) return;
      event.preventDefault();
      const pos = destination(event);
      if (pos !== null && saved.doc === editor.state.doc && editable) changeBlock(editor, saved.block, 'down', pos);
    };
    const cancel = () => { drag.current = null; setDropAt(null); };
    const escape = (event: KeyboardEvent) => { if (event.key === 'Escape' && drag.current) { drag.current.cancelled = true; suppressClick.current = true; setDropAt(null); event.preventDefault(); } };
    window.addEventListener('pointermove', move, { passive: false }); window.addEventListener('pointerup', end);
    window.addEventListener('pointercancel', cancel); window.addEventListener('blur', cancel); window.addEventListener('keydown', escape);
    return () => { drag.current = null; window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', end); window.removeEventListener('pointercancel', cancel); window.removeEventListener('blur', cancel); window.removeEventListener('keydown', escape); };
  }, [editor, editable]);

  if (!editable) return null;
  const close = () => { setMenu(null); grip.current?.focus(); };
  const act = (action: 'duplicate' | 'delete' | 'up' | 'down') => { if (menu) changeBlock(editor, menu, action); setMenu(null); };
  const format = (action: 'bold' | 'italic' | 'strike' | 'code') => {
    const chain = editor.chain();
    ({ bold: () => chain.toggleBold(), italic: () => chain.toggleItalic(), strike: () => chain.toggleStrike(), code: () => chain.toggleCode() })[action]().run();
    editor.view.focus();
  };
  return <>
    <div className="editor-block-controls" style={{ top: offset }} role="group" aria-label="Current block controls">
      <button type="button" aria-label="Insert block" title="Insert a block" onMouseDown={e => e.preventDefault()} onClick={() => {
        setMenu(null); insertBelow(editor, active);
        const body = editor.view.dom.closest('.focus-editor-body')?.getBoundingClientRect(), caret = editor.view.coordsAtPos(editor.state.selection.from);
        onInsert({ top: body ? caret.bottom - body.top + 8 : caret.bottom, left: body ? caret.left - body.left : caret.left });
      }}><Plus size={16}/></button>
      <button ref={grip} type="button" aria-label="Block actions" title="Drag to move · Block actions (Alt+Shift+B)" aria-haspopup="menu" aria-expanded={!!menu} onPointerDown={event => {
        if (event.button !== 0) return;
        event.preventDefault(); suppressClick.current = false;
        drag.current = { block: active, doc: editor.state.doc, pointerId: event.pointerId, x: event.clientX, y: event.clientY, active: false, cancelled: false };
        event.currentTarget.setPointerCapture?.(event.pointerId);
      }} onDragStart={event => event.preventDefault()} onKeyDown={() => { suppressClick.current = false; }} onClick={() => {
        if (suppressClick.current) { suppressClick.current = false; return; }
        setMenu(menu ? null : active);
      }}><GripVertical size={16}/></button>
    </div>
    {dropAt !== null && <><div className="editor-drop-line" style={{ top: dropOffset }}/><div className="editor-drop-hint" role="status">Release to move this block</div></>}
    {menu && createPortal(<div ref={panel} className="editor-block-menu" role="menu" aria-label="Block actions" style={menuPosition} onKeyDown={event => {
      if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); }
      if (event.key === 'ArrowDown' || event.key === 'ArrowUp') {
        event.preventDefault(); const items = Array.from(panel.current!.querySelectorAll<HTMLButtonElement>('button:not(:disabled)')); const i = items.indexOf(document.activeElement as HTMLButtonElement); items[(i + (event.key === 'ArrowDown' ? 1 : -1) + items.length) % items.length]?.focus();
      }
      if (event.key === 'Tab') setMenu(null);
    }}>
      <span className="editor-menu-label">This block</span>
      <button type="button" role="menuitem" disabled={menu.index === 0} onClick={() => act('up')}><ArrowUp size={15}/>Move up</button>
      <button type="button" role="menuitem" disabled={menu.index === blocks.length - 1} onClick={() => act('down')}><ArrowDown size={15}/>Move down</button>
      <button type="button" role="menuitem" onClick={() => act('duplicate')}><Copy size={15}/>Duplicate block</button>
      <button type="button" role="menuitem" className="editor-block-delete" onClick={() => act('delete')}><Trash2 size={15}/>Delete block <kbd>Undo available</kbd></button>
    </div>, document.body)}
    {selected && createPortal(<div ref={toolbar} className="editor-selection-toolbar" role="toolbar" aria-label="Text formatting" title="Format selection (Alt+F10)" style={bubble} onKeyDown={event => { if (event.key === 'Escape') { event.preventDefault(); editor.commands.setTextSelection(editor.state.selection.to); editor.view.focus(); } }} onMouseDown={event => { if (!(event.target instanceof HTMLSelectElement)) event.preventDefault(); }}>
      <select aria-label="Text style" value={editor.isActive('heading', { level: 1 }) ? 'h1' : editor.isActive('heading', { level: 2 }) ? 'h2' : editor.isActive('codeBlock') ? 'code' : editor.isActive('taskList') ? 'task' : editor.isActive('bulletList') ? 'bullet' : editor.isActive('orderedList') ? 'number' : editor.isActive('blockquote') ? 'quote' : 'text'} onChange={event => {
        const c = editor.chain();
        switch (event.target.value) {
          case 'h1': c.setHeading({ level: 1 }).run(); break;
          case 'h2': c.setHeading({ level: 2 }).run(); break;
          case 'bullet': c.toggleBulletList().run(); break;
          case 'number': c.toggleOrderedList().run(); break;
          case 'task': c.toggleTaskList().run(); break;
          case 'quote': c.toggleBlockquote().run(); break;
          case 'code': c.toggleCodeBlock().run(); break;
          default: c.setParagraph().run();
        }
        editor.view.focus();
      }}><option value="text">Text</option><option value="h1">Heading 1</option><option value="h2">Heading 2</option><option value="bullet">Bullet list</option><option value="number">Numbered list</option><option value="task">Checklist</option><option value="quote">Quote</option><option value="code">Code block</option></select>
      {([{ name: 'Bold', icon: Bold, action: 'bold' }, { name: 'Italic', icon: Italic, action: 'italic' }, { name: 'Strikethrough', icon: Strikethrough, action: 'strike' }, { name: 'Inline code', icon: Code, action: 'code' }] as const).map(item => <button key={item.action} type="button" aria-label={item.name} aria-pressed={editor.isActive(item.action)} onClick={() => format(item.action)}><item.icon size={16}/></button>)}
    </div>, document.body)}
  </>;
}
