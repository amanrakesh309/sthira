# Inline editor controls

The main page workspace keeps one Markdown-backed rich editor. Specialized outcome/review editors retain their existing editing flows. The editor has no persistent formatting toolbar.

- The active or hovered top-level block has a quiet plus and grip in its left gutter. Controls also
  become visible when reached by keyboard; empty pages show “Press / to insert blocks”. These hints
  are presentation only and never become document content.
- Plus opens the existing searchable block picker. An empty paragraph is reused; a nonempty block
  gets an empty paragraph below it. Opening the picker never inserts a slash into saved text.
  Existing typed slash queries remain supported, including cancellation and IME input.
- The grip opens block actions and supports dragging within the same editor. Move up/down provide
  keyboard and single-pointer alternatives. Duplicate and delete use the editor's undo history.
  Pointer capture keeps reordering inside the editor instead of exporting OS drag data. Drops
  outside the editor, cancelled gestures and changed-document snapshots never move a block.
  Lists, quotes, tables and embedded media move as complete top-level groups, preserving their
  content and Markdown representation. This does not change artifact identity, authorship,
  project membership or evidence relationships. External drops and stale drag snapshots cannot
  move a block through these controls.
- The native window lets WebKit receive editor drag events. OS file drops are blocked in the
  renderer; image/audio and reviewed imports continue through their explicit validated pickers.
- Selecting text shows a compact formatting menu with text styles, emphasis and inline code.
  Applying a format preserves the selection and ordinary Undo. Alt+F10 focuses this menu;
  Escape returns to writing. Alt+Shift+B focuses the current block's actions. Standard editor
  keyboard shortcuts remain available.
- Structure, Dictate, Refine and Derive are page-wide actions in Page actions. Their existing
  enabled-workflow, review, save, cancellation and public-beta restrictions still apply. Image,
  audio, tables and other supported insertions remain in the block picker.
- Read-only, loading and mutation-locked documents expose no active block or formatting controls.
  Compact desktop gutter buttons use 28px widths; coarse-pointer controls expand to 44px hit areas. Controls follow Sthira's semantic theme and reduced-motion rules. Popovers stay within the
  viewport and do not create another document editor.

This describes the interaction contract. Browser preview, component tests, native macOS execution,
real inference and assistive-technology acceptance remain distinct verification layers.
