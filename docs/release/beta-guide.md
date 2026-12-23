# Personal beta guide

Sthira's personal beta focuses on offline pages and projects, reviewed local imports,
and backup/restore. All AI generation, including guided case studies and self-reviews, is deferred. See the
[included and deferred scope](../features/public-beta.md). Research/Agent, skills,
workflow packs, dictation and schedules are outside this beta. Existing saved data
and preferences remain preserved behind the release gates.

## Availability and terms

The current Linux reference update, 0.1.1 beta.2, is [available on GitHub](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.2-linux). It targets
Ubuntu 24.04-family x86_64 with glibc 2.39+, GTK 3 and WebKitGTK 4.1. Its installer comes from
accepted source `8e49879` on `master`; the release includes the original build-stage receipts and a
separate native acceptance receipt. Read that receipt for the executed scope and exclusions.

This refresh fixes reference creation/preview in the older Linux beta and uses the same application
source as the published Mac beta. Both keep the same personal feature gates. The app/Debian version
remains 0.1.1: close Sthira and back up first, then use `apt install --reinstall` with the new local
Debian package when replacing an existing 0.1.1 installation. See the
[Linux installation command](linux-beta.md#install-upgrade-and-remove). Earlier release/tag/assets
stay unchanged.

The initial [Mac tester prerelease](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.1-macos)
targets Apple silicon, with a macOS 15 build minimum. Its native GUI checks were run on macOS 27.2.1.
It is ad-hoc signed and unnotarized; macOS may block first launch, and managed Macs may prohibit it.
Apple signing follows later. See the [Mac guide](macos-beta.md) and the release's own native receipt.

Both packages have bounded native checks for saving/reopening, references/backlinks, saved-body
search and personal recovery. Backups are tested in both directions: Linux format 1 to Mac and
Mac format 2 to Linux, including Unicode, authorship, history, project membership, references,
Markdown and managed PNG/WAV files. Linux GUI execution uses an isolated Ubuntu VM with software
rendering; this does not certify physical GPU/audio hardware or every desktop. Mac architecture,
Gatekeeper and accessibility limits remain explicit.

Official release tags identify accepted commits on `master`. Later documentation commits do not
replace the installer or retarget its tag. Integration branches and CI artifacts remain development
inputs. Download only a published prerelease's assets and retain their notices. The owner approved
an initially ad-hoc-signed macOS beta through GitHub, with the future website linking to the same
assets. Apple Developer ID signing and notarization follow later; native acceptance and an explicit
unnotarized-beta notice remain required. Windows is deferred.

Sthira uses the [MIT licence](../../LICENSE), including its warranty disclaimer. Dependencies retain
their own terms. The Linux download ZIP includes a conservative Rust/npm notice inventory and
corresponding sources for the five MPL-licensed crates. The Mac release provides those notices and
checksum-verified sources in its separate notices archive; retain it with the installer. System
packages retain their distribution licences. This beta
promises no hosted account/sync service, paid entitlement or automatic update service.

The earlier [0.1.1 beta.1 update](https://github.com/amanrakesh309/sthira/releases/tag/v0.1.1-beta.1-linux)
fixed concurrent Save/Undo Markdown-mirror publication. That installer's bounded historical
software-emulated Ubuntu native acceptance includes a genuine upgrade from the original public 0.1.0 package,
offline capture/edit/save/reopen, search, reviewed single-file Markdown import, backup/restore into a
fresh folder, clean startup and purge/reinstall retaining all recorded QA vault files. Dependencies
were already installed in this overlay; this is not a second clean OS provisioning test.

Physical GPU/compositor, other distributions/desktops and broader accessibility acceptance remain
open. An earlier candidate had bounded native 125% scaling, constrained-window and Orca checks; those
are historical execution. These layout checks were not rerun on 0.1.1, and its QA audio setup failed
before Orca interaction. Independent feedback follows publication under the owner's approval.
The original 0.1.0 release/tag/assets remain unchanged and predate the mirror fix. The first launch
missed its 06:00 IST target and was published at 20:55 IST on 16 December 2026.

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
4. Install using the platform guide: [Linux](linux-beta.md) or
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
