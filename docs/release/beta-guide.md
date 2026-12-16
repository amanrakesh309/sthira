# Personal beta guide

Sthira's personal beta focuses on offline pages and projects, reviewed local imports,
and backup/restore. All AI generation, including guided case studies and self-reviews, is deferred. See the
[included and deferred scope](../features/public-beta.md). Research/Agent, skills,
workflow packs, dictation and schedules are outside this beta. Existing saved data
and preferences remain preserved behind the release gates.

## Availability and terms

The owner selected a Linux-only public [GitHub prerelease](https://github.com/amanrakesh309/sthira/releases),
with macOS downloads pending.
Official release tags and packages come from an accepted commit on `master`; integration
branches remain development/QA inputs. Merging a branch does not publish a download.
A candidate build or CI artifact is not a public download or platform acceptance result.
Download only a published prerelease's installer matching your OS and architecture,
and read its specific limitations before installing. No public installer is currently
certified by this guide. Mac downloads still require Developer ID signing, notarization
and native acceptance; Windows is deferred. The Linux baseline is Ubuntu 24.04 x86_64
with glibc 2.39+, GTK 3 and WebKitGTK 4.1; its current package needs matching acceptance.

Sthira's own software is provided under the [MIT licence](../../LICENSE), including
its warranty disclaimer. Third-party components retain their own licences. The bundle
includes the existing Whisper notices, Lucide notice and Sthira licence; the complete
distribution notice inventory remains a release check. This guide promises no hosted
service, account, sync, paid entitlement or automatic update service.

## Data flows

Personal pages, projects and history are saved in the local vault. Capture and editing
do not need an account, model or network connection. Included workflows do not send document
context to a model. Saved model connections remain preserved, and discovery can contact their
configured endpoints. Development AI requests can send selected context remotely; review the
provider's own terms before using those experiments with private work.
Remote Markdown image URLs can contact their hosts when rendered. Development-only web
search sends queries to the chosen search provider and is gated out of this beta.

Provider keys use the platform credential store; backups exclude them. A restored vault
at a new path needs its keys entered again. Backups are unencrypted and can contain private
content. Old raw vault copies may contain legacy keys. UI preferences and unsent drafts
are separate from saved-vault backups. See [storage and recovery](../../README.md#storage-privacy-and-backups).

## Updates and recovery

1. Save your edits, create a personal backup from Settings, and keep it outside the vault.
2. Quit Sthira completely. Read the new release's requirements, migration and recovery notes.
3. Obtain its installer from this repository's published prerelease. Check the listed SHA-256
   hashes to detect damaged or changed bytes; hashes alone do not establish publisher identity.
   Follow the platform's signing/authenticated-distribution guidance. Never disable Gatekeeper
   or strip quarantine to treat a Mac candidate as verified.
4. Install using the platform guide: [Linux](linux-beta.md) or, after public acceptance,
   [macOS](macos-beta.md). Retain your backup and confirm saved content after restart.
5. If an upgrade fails, stop using that vault and preserve both it and the backup. Report the
   failure. Restore the backup into a new empty folder with a compatible Sthira version;
   inspect that copy before continuing. Do not open a migrated database with an older binary
   unless the release notes explicitly confirm compatibility.

There is no automatic update or rollback service. A backup is a snapshot, not device sync.
Uninstalling the app does not intentionally delete your vault; deleting personal knowledge
is a separate action. See the [backup contract and limits](../features/personal-backups.md).

## Feedback

Email **amanrakesh309@gmail.com**. Include app version, OS/architecture, installer source,
steps, expected/actual behavior, and a small synthetic reproduction if possible. Redact
screenshots and logs. Do not send API keys, private project text, backups or your vault.
No response-time commitment is made for this beta. Independent tester acceptance remains
open and must not be represented as completed customer validation.
