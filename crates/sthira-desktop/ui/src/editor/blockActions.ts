import { SLASH_QUERY_PATTERN } from './slashQuery';
import type { Editor } from '@tiptap/core';
import type { Node } from '@tiptap/pm/model';
import { closeHistory } from '@tiptap/pm/history';
import { Selection } from '@tiptap/pm/state';

export interface DocumentBlock { pos: number; index: number; node: Node }
export function documentBlocks(editor: Editor): DocumentBlock[] {
  const blocks: DocumentBlock[] = [];
  editor.state.doc.forEach((node, pos, index) => blocks.push({ node, pos, index }));
  return blocks;
}
export function blockAt(editor: Editor, position: number): DocumentBlock {
  const blocks = documentBlocks(editor);
  return blocks.find(block => position >= block.pos && position < block.pos + block.node.nodeSize) || blocks[blocks.length - 1];
}
export function changeBlock(editor: Editor, block: DocumentBlock, action: 'duplicate' | 'delete' | 'up' | 'down', before?: number): boolean {
  if (!editor.isEditable || editor.isDestroyed || editor.state.doc.nodeAt(block.pos) !== block.node) return false;
  const blocks = documentBlocks(editor), end = block.pos + block.node.nodeSize;
  const tr = closeHistory(editor.state.tr);
  let selection = block.pos;
  if (action === 'duplicate') {
    tr.insert(end, block.node);
    selection = end;
  } else if (action === 'delete') {
    tr.delete(block.pos, end);
  } else {
    const destination = before ?? (action === 'up' ? blocks[block.index - 1]?.pos : blocks[block.index + 1] && end + blocks[block.index + 1].node.nodeSize);
    if (destination === undefined || destination === block.pos || destination === end || ![...blocks.map(b => b.pos), editor.state.doc.content.size].includes(destination)) return false;
    selection = destination > block.pos ? destination - block.node.nodeSize : destination;
    tr.delete(block.pos, end).insert(selection, block.node);
  }
  tr.setSelection(Selection.near(tr.doc.resolve(Math.min(selection + 1, tr.doc.content.size))));
  editor.view.dispatch(tr.scrollIntoView());
  editor.view.focus();
  return true;
}

export function insertBelow(editor: Editor, block: DocumentBlock): void {
  if (!editor.isEditable || editor.isDestroyed || editor.state.doc.nodeAt(block.pos) !== block.node) return;
  const { $from } = editor.state.selection;
  if ($from.depth && blockAt(editor, editor.state.selection.from).pos === block.pos && SLASH_QUERY_PATTERN.test($from.parent.textBetween(0, $from.parentOffset))) { editor.view.focus(); return; }
  if (block.node.isTextblock && !block.node.content.size) {
    editor.commands.setTextSelection(block.pos + 1);
  } else {
    const pos = block.pos + block.node.nodeSize;
    const tr = editor.state.tr.insert(pos, editor.schema.nodes.paragraph.create());
    tr.setSelection(Selection.near(tr.doc.resolve(pos + 1)));
    editor.view.dispatch(tr);
  }
  editor.view.focus();
}
