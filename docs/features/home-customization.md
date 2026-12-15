# Personal Home customization

Home starts with your standard three-section workspace: **Capture and ask**, **Your projects**, and **Pick up where you left off**. Until you save a custom layout, Home keeps its default arrangement without writing extra settings to your vault.

## Customize Home in Settings

Select **Settings → Home layout** to edit its arrangement in Settings:

- Set an optional **Home title** and **Description (optional)**.
- Add content with **Add section** or place a second block into a single-block row with **Add to row**:
  - **Home sections**: place **Capture and ask**, **Your projects**, or **Pick up where you left off** once each.
  - **Saved item**: add a compact link to an existing personal page, project, or (in development builds) saved custom object.
  - **Object-type list** *(development builds)*: show a compact live list of a chosen object type with `3`, `5`, or `8` items, its item count, and a **View all** button opening that collection.
- Arrange rows vertically or side by side:
  - Each row holds one full-width block or two side-by-side blocks.
  - Use **Two columns** to combine a row with the row below it, or **Stack** to split a two-column row back into full-width rows.
  - Use the row reorder buttons and per-block **Move left**, **Move right**, **Move up**, **Move down**, and **Remove from Home** controls to adjust placement.
  - Use **Show on Home** to hide or reveal a row without losing its saved blocks. Hidden rows remain available during customization.
  - Narrow windows stack two-column rows cleanly while keeping your saved desktop column preference intact.

Any text typed into **Capture and ask** stays intact while you reorder, add, or temporarily hide sections during customization. It also survives leaving Home and returning during the same app session. The draft retains its selected workflow, explicit model choices, saved-page scope and web toggle; returning never submits it. Missing saved models or projects remain unavailable rather than silently widening the selection.

Successful submission clears only the matching submitted draft before navigation. Failed saves and newer text entered while an older save finishes remain recoverable. Explicit clearing and vault reset clear the session draft. It is held in app memory, not written into the vault or browser storage, and does not survive app quit or crash.

## Saving, canceling, and backups

- Layout fields and movement controls pause while saving or reloading so a pending save cannot discard later edits. Vault reset clears the unsent Capture text and mode.
- Legacy v1 layouts retain hidden sections and saved-card destinations as hidden v2 rows.
- **Save Home** writes your layout to the current personal vault (`home_layout_v1`) with revision verification so stale edits do not overwrite newer changes.
- **Cancel** discards unsaved edits and leaves the last saved layout intact.
- **Reset layout** restores the default three-row layout inside your draft and only persists when you choose **Save Home**.
- Removing a block from Home never deletes its underlying project, page, or object. If a saved target is later deleted in the vault, Home displays an honest unavailable state until you remove or replace it.

Personal backups include your saved Home layout using format-3 archives (earlier app versions cannot restore format-3 backups, while format-1 and format-2 archives remain readable). Object-type lists and individual custom-object links stay hidden in public-beta builds.
