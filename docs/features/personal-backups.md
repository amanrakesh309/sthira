# Personal backup and restore

This implements launch-readiness gate L04 for the personal Linux and macOS desktop candidates. It is
separate from team workspace recovery and document export. Tests use disposable vaults.

## Contract

- Create a local portable backup from Settings → Workspace & Data, without an account, model,
  network, or unlocked keyring. Flush the active editor first; failed saves block backup.
- Capture a consistent database read transaction: saved documents, stable identities, authorship,
  revisions, projects, memberships, references, canvases, object data, memory, conversations,
  agent/import history, templates, provider configuration and preferences. Include supported
  UTF-8 Markdown files outside private metadata directories. Supported file paths use non-hidden,
  portable relative `.md` names; unsupported saved paths block export rather than dropping a document.
  Do not copy arbitrary vault files.
- Use a versioned, bounded logical JSON format, with an exact table/column allowlist and SHA-256
  corruption check. Never accept executable SQL or a raw SQLite file as a portable backup.
  A checksum does not establish who created a backup. Backups contain private content and are
  unencrypted; users choose where to store them. Secrets typed into notes remain note content.
- Exclude provider/search keys and references, credential namespaces, account/session state, local
  agent credential files, active external grants and notification queues. Preserve external-agent
  history with disabled connection identities. Restored connections require new authorization.
- Preview the backup's capture time, counts, checksum and exact destination. Restore to a new
  folder beneath the selected parent, with an explicit confirmation. Keep the current vault open
  and unchanged; offer an explicit Open restored vault action after success. Never merge into or
  overwrite a populated or empty existing folder. Do not silently change the app's startup vault.
- Rebuild the database using the installed schema and bound values, validate foreign keys and
  integrity and authorship constraints, restore files in a private staging folder, sync, then publish with an atomic operation
  that refuses existing destinations. Cancellations and failures before publication leave no
  destination. Linux uses exclusive `renameat2`; macOS uses `renamex_np` with `RENAME_EXCL`.
  A filesystem that cannot provide exclusive publication fails without a non-atomic fallback.
  Interrupted staging is never opened as a vault; retries use a new staging folder.
- Validate paths and reject traversal, symlinks and ambiguous file destinations. Recheck the chosen
  destination at commit. A preview holds the exact validated archive, so replacing the source file
  cannot change what is restored after review. Restore pauses scheduled topics and interrupts
  unfinished work; it never resumes models, reconnects agents or signs into an account.
- Database state is consistent; Markdown files are captured individually and may reflect external
  edits. Pending unsaved editor text is outside a backup unless the editor flush succeeds. Unsupported
  attachments outside the managed media folder, local model/runtime downloads, UI browser storage and team data are outside this format.

Imported image/audio files in the managed media folder are included, with content and identifier validation before restore. Archives containing a saved personal Home layout use format version 3. Without a saved Home layout, media archives use version 2 and text-only archives use version 1. All three formats remain readable in the current app; Home layout restores to the new vault with a fresh vault identity. Older app versions cannot restore format-3 backups.

Initial limits: 128 MiB encoded archive, 250,000 database rows, 10,000 Markdown files and 16 MiB per
Markdown file, plus up to 64 MiB of managed media (10 MiB per image, 20 MiB per audio file). Schema compatibility is separate from archive format: supported schema 30–35 archives restore into the current schema 36 through exact historical inventories and explicit additive defaults. Schema 36 retains personal preset suggestions and immutable skill receipts, with a per-run expectation marker and staged domain validation before publication. Older archives receive only the new zero marker and no skill receipts; unrelated checksum, column and credential checks remain strict. Other newer/incompatible schemas are rejected. This compatibility has engine integration coverage; native restore-dialog and binary downgrade acceptance are separate.
Native file selection and exclusive directory publication have implementations for Linux and macOS;
architecture, filesystem, minimum-OS and distribution acceptance remain separate checks.
Limits and unexecuted platforms remain in [known limitations](../known-limitations.md).
