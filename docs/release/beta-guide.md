# Personal beta guide

Sthira's personal beta focuses on offline pages and projects, reviewed local imports,
and backup/restore. All AI generation, including guided case studies and self-reviews, is deferred. See the
[included and deferred scope](../features/public-beta.md). Research/Agent, skills,
workflow packs, dictation and schedules are outside this beta. Existing saved data
and preferences remain preserved behind the release gates.

## Availability and terms

The first limited Linux tester prerelease is [available on GitHub](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.0-beta.1-linux). It targets
Ubuntu 24.04-family x86_64 with glibc 2.39+, GTK 3 and WebKitGTK 4.1. Its installer comes from
accepted `master` commit `cc73623`; the release includes the original build-stage receipts and a
separate native acceptance receipt. Read that receipt for the executed scope and exclusions.

Official release tags identify accepted commits on `master`. Later documentation commits do not
replace the installer or retarget its tag. Integration branches and CI artifacts remain development
inputs. Download only a published prerelease's assets and retain their notices. The owner approved
an initially ad-hoc-signed macOS beta through GitHub, with the future website linking to the same
assets. Apple Developer ID signing and notarization follow later; native acceptance and an explicit
unnotarized-beta notice remain required. Windows is deferred.

Sthira uses the [MIT licence](../../LICENSE), including its warranty disclaimer. Dependencies retain
their own terms. The ZIP includes a conservative Rust/npm notice inventory and corresponding sources
for the five MPL-licensed crates; system packages retain their distribution licences. This beta
promises no hosted account/sync service, paid entitlement or automatic update service.

The tester release has bounded software-emulated Ubuntu native acceptance. Physical GPU/compositor,
other distributions/desktops, native 125% scaling, constrained-window and assistive-technology
acceptance remain open. Independent feedback follows publication under the owner's approval.
The 06:00 IST launch target was missed; publication occurred at 20:55 IST on 16 December 2026.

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
