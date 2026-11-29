# Sthira 0.1.0 beta 1

**Draft test candidate. Public release is pending Mac acceptance, real-provider outcome checks, and Developer ID signing/notarization.**

Sthira turns selected project knowledge into a reviewable technical case study or performance self-review. This first beta focuses on personal, local-first work.

## Included

- Capture and edit Markdown-backed pages without an account or model.
- Organize personal projects, search saved knowledge, and follow references and backlinks.
- Review and import local Markdown/text into a project.
- Connect a model through the first outcome guide, test its connection, and explicitly enable Draft.
- Select saved source pages, generate either outcome, inspect evidence and producing-model attribution, edit the draft, and explicitly save or export Markdown.
- Back up personal knowledge without credentials and restore into a fresh folder.
- Store provider/search credentials in native secure storage, with visible migration failure and retry.

## macOS candidates

The attached Apple silicon and Intel app/DMG candidates target macOS 15 or newer. The app version is 0.1.0; the planned beta tag is `v0.1.0-beta.1`.

These candidates are **ad-hoc signed and not notarized**. Public downloads will require Developer ID signing and notarization. Native Mac file panels, interactive editing, install/upgrade, Cmd+Q/Dock Quit, locked-Keychain recovery and accessibility still require hands-on acceptance.

Fresh Mac installs use `~/Library/Application Support/app.sthira.desktop/vault`. An existing `~/.sthira/vault` stays at its original path. Personal backups exclude credentials; a restored vault at a new path needs its provider keys entered again.

Use the ARM64 candidate for an Apple silicon Mac and x86_64 for an Intel Mac. Each app ZIP preserves the app bundle; each DMG contains the app for copying to Applications. The attached checksums cover the final asset filenames. Candidate/validation JSON files retain the original build provenance.

## Verified scope

[Native CI for commit 3286117](https://github.com/amanrakesh309/sthira/actions/runs/46279753527) passed on macOS 15 for Apple silicon and Intel: path and IPC/exit-handshake tests, synthetic cross-process Keychain persistence, core recovery/credential/outcome integration tests, app/DMG creation, checksums/signature integrity, copied-app process startup with an isolated SQLite vault, and packaged MCP-entry denial.

Core generation tests in that run use synthetic fixtures. These results do not establish actual-model output quality, interactive WebView rendering, Finder/Gatekeeper acceptance or a clean-machine upgrade.

Follow-up Linux engine checks found a local Ollama structured-generation issue. Sending the full
schema and disabling thinking fixed the observed connection-test timeout. Full real-model acceptance
still fails: `qwen3:4b` timed out for both outcomes; `lfm3:latest` timed out for the case study and
returned a self-review rejected by content validation. No outcome page was saved. These checks use
synthetic sources and actual local inference; they do not establish native GUI or cloud acceptance.
Separate Linux engine checks through a configured OpenAI-compatible cloud gateway completed both
synthetic outcomes with review/save/export and reopening. Manual review prompted clearer
instructions separating requirements from measured results and requiring per-claim citations.
The updated case study passes. A follow-up self-review timed out without saving a page; a separate
targeted retry completed with the corrected citations and save/export/reopen checks. The timeout
remains an open reliability finding.
Actual-model reliability, broader quality and native acceptance remain open; a gateway alias does
not independently verify the upstream model identity.
The attached `3286117` candidates predate this adapter fix. Rebuild and revalidate the accepted
source before replacing assets or publishing this draft.

## Deferred from this beta

Team accounts/collaboration, agents and external MCP connections, web Research/Plan, background trackers, document chat and AI editing, graph/canvas editing, custom object/template management and app-managed local Resume packs remain available in development builds. Public-beta gates preserve their saved data and preferences. Windows comes later.

## Data and model privacy

Capture and saved knowledge work offline. Explicit model requests send selected context to the configured provider, which may process it remotely. Remote Markdown images can contact their hosts. Review generated claims, metrics and individual ownership against the cited sources before saving or sharing.

## Before publishing

- Complete interactive Mac acceptance, actual-provider checks and the remaining launch gates.
- Replace ad-hoc candidates with signed/notarized, revalidated files and regenerate checksums.
- Finalize beta usage/licensing terms, support/feedback details and recovery/update instructions.
- Confirm the release tag points to the exact accepted source and that the attached assets match it.

This release stays a draft until those checks are complete.
