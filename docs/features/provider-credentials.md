# Provider and search credentials

This change implements launch gate L02 from [launch readiness](../launch-readiness.md).
Implementation and acceptance are separate; remaining execution limits stay in
[known limitations](../known-limitations.md).

## Storage and migration contract

- Model and search settings keep opaque references, not new plaintext keys, in SQLite. Native
  credential storage holds the secret and its provider/kind/protocol/endpoint binding. The Linux
  implementation uses Secret Service with encrypted sessions and disabled permission prompts;
  a locked/missing default collection fails promptly so startup can continue. Unlock or initialize
  the desktop keyring outside Sthira before retrying. There is no plaintext or in-memory production fallback.
- Scope combines a persistent credential namespace with the canonical database path. Desktop,
  CLI and background work opening the same vault resolve the same entries. Copying/restoring a
  database elsewhere requires reconnecting its provider credentials; a backup is not authority to
  retrieve the original vault's keys. Resetting personal content preserves connection settings.
- Every replacement uses a fresh immutable entry. Verify a write by reading it back before
  publishing its reference. A failed database transaction leaves the old credential usable and
  attempts to remove only the newly staged entry. Cleanup failure must never delete the old entry.
  A crash or failed best-effort cleanup can leave unreferenced entries in the native store; they
  are never reused by migration or dispatch. Replaced/deleted keys are removed after database commit
  when the store permits it. This is not a guarantee of secure erasure from OS backups.
- Migrate all legacy model/search keys in one database transaction, after every secure write has
  been verified. Interrupted or failed migration keeps the original keys. Retrying is safe; a
  committed reference always names an entry verified before commit.
- Personal capture/editing remains available when migration or credential storage is unavailable.
  Credential-dependent requests fail visibly, without sending opaque references or falling back to
  legacy plaintext. Settings can retry migration after the keyring is unlocked.
- Successful migration enables SQLite secure deletion and attempts WAL checkpoint/truncation.
  If another process holds an old snapshot, retain a cleanup-pending notice and retry later.
  Existing backups and copies are not rewritten or remotely erased.
- Settings returns credential presence and migration status, never the saved secret. An unchanged
  key field preserves its stored credential. A submitted replacement is retained in the form on
  failure and cleared from the form after successful save. Native request code resolves keys only
  for the saved endpoint/protocol; changing either requires explicitly supplying a new key.
  Credential-bearing HTTP adapters do not follow redirects to another endpoint.
- Missing, locked, malformed or inaccessible entries produce fixed messages without raw backend
  responses or key material. Model/search error bodies redact the active key if a provider echoes
  it. Provider/search secrets do not belong in page exports or diagnostics.

## Required verification

Use disposable vaults and injected fault-capable credential backends for deterministic tests.
Cover complete migration/reopen, key replacement, empty/unchanged fields, secure-write failure,
readback mismatch, missing entries, database rollback/commit failure, interrupted partial staging,
cleanup failure and concurrent migration. Verify exact endpoint/protocol binding and copied-vault
isolation. Corroborate model discovery/generation and search with authenticated loopback services;
no request may carry an opaque reference or a key after storage/binding failure. Verify redacted
Settings responses and draft retention through UI failures. Finally exercise a private native
Linux Secret Service/keyring and reopen/CLI access; mock backends do not establish OS persistence.

macOS/Windows stores and platform acceptance require their native environments. Hosted team
credentials remain separate from a member's personal provider/search keys.

## Running isolated Linux keyring checks

Run `tools/test-provider-keyring-linux.sh` with D-Bus, GNOME Keyring, `gdbus`, ripgrep and the
Rust toolchain installed. It creates fresh XDG directories and a private D-Bus session, starts a
disposable Secret Service, and explicitly opts into the ignored platform test. It never uses the
owner's session bus or keyring. The test migrates synthetic model/search keys, resolves them in a
separate process through `Engine::attach`, then verifies unavailable-service and locked-collection errors, preserved legacy migration, and
offline personal capture. Ordinary `provider_credentials_test` uses an injected fault backend.

A matching CLI/desktop build is required after migrating a vault. Older versions that expect
plaintext database keys cannot use the new references. Native credential storage protects keys
at rest according to OS policy; it does not encrypt the rest of the vault or grant protection from
applications already running with the user's OS permissions.
