# Sthira 0.1.0 beta 1

**Draft candidate notes. Public downloads remain pending exact-package acceptance.**

Sthira turns selected project knowledge into a reviewable technical case study or
performance self-review. This beta focuses on personal, local-first work.

## Included

- Capture and edit Markdown-backed pages without an account or model.
- Organize personal projects, search saved knowledge, and follow references/backlinks.
- Review and import local Markdown/text into a project.
- Configure and test a model, explicitly enable Draft, and select saved source pages.
- Generate either guided outcome, inspect evidence and producing-model attribution,
  edit the draft, and explicitly save or export Markdown.
- Back up personal knowledge without credentials and restore into a fresh folder.
- Store provider keys in native secure storage, with visible migration failure/retry.

## Candidate identity and platform limits

Read the attached candidate and validation JSON for the exact source revision,
architecture, build profile, package hashes and checks executed. Historical CI or
another commit's screenshots are not acceptance evidence for these files. Final
release notes must identify the accepted commit and candidate run before publication.

Mac candidates target macOS 15 or newer, with separate Apple silicon ARM64 and Intel
x86_64 packages. Ad-hoc candidates are private review builds, not notarized downloads.
No Developer ID credentials are currently available. Public Mac downloads remain
blocked by signing/notarization and the remaining interactive native acceptance.

The Linux baseline is Ubuntu 24.04 x86_64, glibc 2.39+, GTK 3 and WebKitGTK 4.1.
A debug CI package is an internal smoke build, not the public release package.
Fresh exact-package install/upgrade, recovery, native and real-provider acceptance
must support every advertised platform. Windows is deferred.

## Deferred

Research/Plan and web search, Agent and external MCP connections, skills, workflow
packs, dictation, background trackers/schedules, document chat/AI editing, team
accounts/collaboration, graph/canvas editing, custom object/template management and
app-managed Resume packs remain development capabilities. Public-beta gates preserve
their saved data and preferences. Nothing resumes automatically on publication.

## Privacy, recovery and feedback

Model requests send explicitly selected context to the configured endpoint, which
may process it remotely. Remote Markdown images can contact their hosts. Review
claims, metrics and individual ownership against saved sources before sharing.
Backups are unencrypted snapshots, exclude credentials and do not synchronize devices.

Sthira is [MIT licensed](https://github.com/amanrakesh309/sthira/blob/codex/master-integration/LICENSE).
Feedback: **amanrakesh309@gmail.com**. Include version, OS and a synthetic reproduction;
never send API keys or your vault. See the
[beta guide](https://github.com/amanrakesh309/sthira/blob/codex/master-integration/docs/release/beta-guide.md)
for data flows, backup-first manual updates and recovery. Final notes must pin these
source links to the accepted tag/commit. Third-party components retain their licences.

## Before publishing

- Complete advertised-platform acceptance and identify the exact passing CI source/run.
- Replace Mac ad-hoc candidates with signed/notarized files and regenerate hashes.
- Finish distribution notice inventory, authenticated download and update guidance.
- Resolve the remaining launch gates and independent tester acceptance explicitly.
- Confirm the tag, attached packages, checksums and public claims all match.

Owner authorization to prepare a public prerelease does not establish these results.
This candidate remains a draft until the required checks and decisions are complete.
