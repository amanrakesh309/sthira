# Connected first-use onboarding

The first Linux public tester profile defers AI generation and first-use AI onboarding. These
controls describe development builds; beta preserves existing settings, pages, drafts and receipts
without enabling workflow changes. See [public-beta scope](public-beta.md).

## Start and resume

Open **Settings → Help & updates → Create a case study or self-review**, or choose **First outcome** from the
welcome. Sign-in, Firebase and a team service are not required. Continue later keeps the guide;
reopen it from Help & updates. Closing Settings returns to the same guide. Existing projects and pages stay
available independently of onboarding.

The guide uses the existing stone/sage surfaces, editorial headings and sans-serif controls. Its
four ordered steps are a real sequence: choose a project, add knowledge, connect a model, and
review/export an outcome. Keep labels and actions left aligned, use 8/16/24/32 spacing and a quiet
selected-step underline, and reuse the rich editor, reviewed importer and outcome dialog. These
workspace-specific choices keep the guide consistent with the rest of Sthira. Fixed header/footer rows and a scrollable body keep the controls usable in narrow
windows and enlarged text; the existing dark tokens provide equivalent surfaces.

## Choose knowledge

- Start a personal project with a starting page, choose an active saved project, or create an empty
  project for reviewed import. Starting-page input is retained on failure. Project/source creation
  and the guide's receipt commit atomically; retries return the same project.
- Import uses the existing local Markdown/text workflow, with destination fixed to the chosen
  project, per-file review and explicit acceptance. Original export files stay untouched. Selected
  files remain mounted while the guide is hidden for Settings; file contents are not guide metadata.
- The optional **Example · Queue migration** creates a separate project with two explicitly fictional,
  externally authored source pages. It never attributes sample achievements to the owner or overwrites
  existing work. It can be kept or removed through ordinary project actions. A performance self-review
  must preserve uncertainty about individual ownership of this example.
- Open the project to edit or add pages, then return using Settings → Help & updates → Create a case study or self-review. The guide
  rechecks actual saved-page counts; viewing a step never fabricates a completed operation.

## Connect a model

Open **AI & Models**, configure the provider, then close Settings to return. Choose an enabled text
model and explicitly **Test selected model**. The test uses the selected provider and credential
resolver, sends only a fixed JSON health-check prompt, and requires a valid model response. Listing
models does not count as successful generation. No project text, memory or search is included.
Failure/cancellation preserves input; changed model metadata or credentials invalidate the test.
Enable **Draft** explicitly before continuing. Other workflows and web grants are unchanged.

## Review and export

**Open guided outcomes** reuses the case-study/self-review flow. Select saved sources explicitly,
inspect exact versions, generate a draft, review/edit it, then save an AI-authored project page.
Private outcome history retains drafts and failed/cancelled runs. Resume it through Recent outcomes
if needed. Copy or native Markdown export finishes the guide only after a saved outcome from this
project has been exported successfully. A cancelled picker, failed clipboard write or unsaved draft
export is not completion. Both output types reuse the same saved knowledge.

## Persistence and scope

Guide fields and progress are private per-vault metadata, with revision checks and session identity.
They are not workspace knowledge, credentials, an inferred achievement or automatic consent to send
pages. Starting another guide requires confirmation and keeps all projects and outcome history.
After a progress conflict, **Reload saved guide** offers explicit recovery; copy local setup text
before replacing unsaved fields. Resetting the vault clears
guide progress and invalidates in-flight tests. Personal backup preserves saved projects/outcomes;
setup drafts and guide preferences are excluded from that logical archive. A restore starts a new
guide and can reuse the restored projects. No database schema change is required.

Implementation is distinct from release-candidate acceptance. Native verification, real-provider
quality, platform coverage and independent-user results must be reported at their executed layers.

## Verification completed

Core integration checks exercise real SQLite and a local HTTP fixture: creation/retry atomicity,
rollback, empty/existing/import guards, fictional external provenance, stale sessions and vault reset,
model failure/invalid output/configuration changes/cancellation, saved-exported completion, deleted
outputs and backup scope. UI checks cover retained input, Settings return, explicit model/Draft actions,
scoped import history, confirmation/reload recovery and late replies after vault reset. Desktop
handler checks cover metadata clearing and test cancellation.

The Linux native app was exercised with an isolated vault and private keyring: fresh welcome, typed
starting page, in-app custom-provider discovery, failed then successful generation test without
source context, explicit Draft enablement, saved/copied case study, restart/resume, separate fictional
example, native file chooser and reviewed import, and saved/copied self-review from imported notes.
Light and constrained dark screenshots were inspected; model-test status and export notices expose
readable descendant text to the native accessibility tree. These use a loopback model fixture. Real
provider quality, other platforms, independent users and final release-candidate acceptance remain
separate launch gates.
