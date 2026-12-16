# Sthira user guide

Sthira keeps personal pages and project knowledge on your device. The first Linux tester beta
includes offline capture, editing, reviewed local import and backup/restore; all AI generation is deferred.
Development builds also expose collaboration pilots and other deferred features.

## Start with your own knowledge

1. Capture a thought from Home. Capture and editing work without an account or model.
2. Create a personal project and add saved pages, or review and import local Markdown/text.
3. Open a project to see its overview. Open a page to edit it; the save indicator shows persistence.
   If a save fails, keep the draft open, resolve the error and retry before closing.
4. Search from the sidebar or use Ctrl+K (Command+K on Mac). References link existing pages;
   attaching a page to a project does not create another copy.

## Home composer

Capture is the default: type your own words and use the arrow or Enter to save a page. Shift Enter adds a new line. Development builds offer a workflow dropdown with Ask, Research, Plan and Draft. Choosing a workflow, model or source does not start work.

Ask answers from saved personal pages with quotes and links, without creating a page. Choose its model and use Sources to restrict retrieval to one project. Research uses saved pages with web access off by default; enable web access explicitly in Sources when wanted. Web runs use web sources, with the saved-page scope controlling local retrieval or fallback. Plan and Draft use your prompt only. AI workflows must be enabled in Settings → Workflows. Public beta retains Capture only.

## Create and review an outcome

This section describes development builds. Guided outcomes and the first-outcome guide are
unavailable in the first public tester beta; saved AI pages and underlying drafts/history remain preserved.

Use the first-outcome guide in Help or Create an outcome from a personal project. Choose the saved
source pages explicitly. In Settings → AI & Models, configure a provider and select an enabled text
model. The guide tests the connection without sending project text. Enable Draft explicitly.

Choose Technical case study or Performance self-review, review the selected source snapshots and
model connection, then generate. A cloud connection sends this selected context to its provider.
Generation creates a private draft, not a saved page. Inspect quotations, metrics, dates, ownership
and missing evidence; exact quotes establish provenance, not factual accuracy. Edit before choosing
Save as page. You can export Markdown with source and model attribution. A timeout is a failure,
not a completed outcome; retain the selections and retry. If source pages change, prepare a fresh
source review before generating or saving.

## Accounts and devices

Personal work does not need sign-in. Signing in with Google is an optional identity feature for the
development collaboration pilot. It does not connect Gmail, read your inbox or automatically upload
your personal vault. Only Google sign-in is implemented, with one active account on this installation;
simultaneous personal profiles and other identity providers are not available. Switching accounts
requires signing out and signing in again. Signing out does not delete personal pages.

In a configured development build, sign-in can provide access to shared workspaces where you have
membership. Shared content is separate from your personal vault. The device list manages account
sessions; it is not a list of synced personal vaults. Revoking a device removes its account access
when checked; it does not remotely erase that device's personal vault. Team sign-in and sharing are
deferred in the personal public beta.

## Move to another device

Personal automatic sync is not available. Signing in on another device does not bring your personal
pages, projects or provider keys with it. Each device starts with its own local vault.

To transfer a snapshot, open Settings → Workspace & Data on the source device, create a personal
backup and transfer the file using a method you trust. On the other supported device, preview the
backup, restore into a new empty folder and explicitly open that restored vault. Existing vaults
are not overwritten or merged. Re-enter provider credentials there; backups exclude keys and
credentials are bound to the original vault path. Keep the original vault and backup until you have
checked the restored pages and history.

This is a manual transfer, not ongoing sync: later edits on either device stay separate. Do not use a
file-sync service to edit the same live database concurrently. Cross-platform restore needs its own
acceptance; unverified Mac/Windows builds should not be treated as supported destinations yet.

## Back up and recover

Use Settings → Workspace & Data to create a backup, inspect its preview and restore into a new empty
destination. A restored vault must be explicitly opened. Cancelling a native file panel makes no
change; an existing destination is refused. Personal backups exclude credentials, account sessions
and unsent team drafts. They are not encrypted: store them somewhere you trust. Markdown outcome
export is useful for sharing a document; use a personal backup to preserve the vault's relationships
and history. Keep regular separate backups even when you use another device.

## Privacy and models

Your personal vault stays local. Explicit model requests send their reviewed context to the selected
connection; a cloud provider may process it remotely. Remote Markdown images can contact their hosts.
Provider keys use native secure storage and are not included in backups. A model subscription or
Google sign-in does not automatically configure model API access. No personal cloud sync is enabled
by connecting a model. Capture, reading and editing saved pages work offline.

## Menus and shortcuts

File opens workspace search and Settings and provides Close window/Quit. View opens Appearance and
controls full screen. Help opens searchable Help, this user guide, keyboard shortcuts and What's new.
macOS keeps app Settings/Quit in the Sthira menu and standard Edit/Window actions in the system menu bar.
Closing or quitting requests a draft save; if saving fails, stay in the app and recover the draft.
Forced termination cannot promise preservation of changes that have not been saved.

Ctrl+K (Command+K on Mac) searches. Ctrl/Command+W closes a document tab where the host allows it;
Ctrl/Command+Shift+W closes the window. Escape closes Help or Settings. Keyboard shortcuts inside an
active dialog belong to that dialog. You can also use the sidebar controls at any time.

## Included and deferred work

The personal beta includes capture/editing, personal projects, references/search, reviewed local
import, personal backup/restore, model setup and the two guided outcomes. Team accounts/collaboration,
agents/MCP, web Research/Plan, background trackers, document chat/AI editing, graph/canvas editing and
custom object/template management are deferred. Personal cloud sync is not implemented. Mac builds
remain candidates pending native acceptance and signing/notarization; Windows comes later.

Read [What's new](../CHANGELOG.md) for the current candidate's additions, improvements and limits.

## Images, audio and voice

In a saved personal page, type **/image** or **/audio**, or choose **Image** or **Audio** from the inline **+** block picker. The selected file is copied into the vault; the original stays untouched. Images support PNG, JPEG, WebP and GIF up to 10 MiB. Audio supports WAV, MP3, Ogg, WebM and M4A up to 20 MiB; playback codecs depend on the device. Project pages use the same controls. Personal backups include managed media, including files retained for revisions/Undo, up to 64 MiB total. A standalone Markdown export contains media references; transfer the personal backup to carry the files.

Development builds also expose **Dictate** in **Page actions**. Dictate records only after Start recording, stops after one minute, and can insert the recorded WAV. The app includes the local Whisper runtime. In Settings → Speech input, download the managed English base.en pack (about 142 MiB), or choose a compatible local GGML `.bin` model. Transcription supports mono input prepared by Sthira, up to two minutes; review the words before inserting them. Download/install details are in the [media and voice guide](features/page-media-and-voice.md). Models stay on this device and are not included in backups. No cloud transcription fallback is enabled. Speech input returns reviewed text for explicit insertion; Read aloud has been removed. Dictation remains outside the public beta pending actual runtime and platform acceptance.

## Customize your Home

Home keeps its default three-section layout until you edit **Settings → Home layout**. In that section: change the optional title and subtitle, add **Home sections**, compact **Saved item** links (pages, projects, or saved objects in development builds), or **Object-type list** previews (development builds), arrange rows vertically or side by side (**Two columns** / **Stack**, plus row and block move controls), or remove blocks without touching source content. Two-column rows stack automatically on smaller windows without overwriting your saved layout.

**Save Home** stores the layout in this personal vault; Cancel leaves the saved layout unchanged. Reset layout prepares the default arrangement for review and still needs Save Home. Removing a block does not delete its project, page, or object; deleted targets show an unavailable state until replaced or removed. Customization preserves unsent capture text and never starts an AI workflow. Personal backup carries the saved layout; it is not account sync. See the [Home customization guide](features/home-customization.md).

## Ask your saved pages (development)

Open Search and choose **Ask your workspace**. Enable **Document chat & workspace answers** in Settings → Workflows and choose a model. Asking sends bounded relevant saved-page excerpts to that model, shows verified quotes and saved source versions, and creates no page. It does not search the web. Questions stay available after failure or stopping while the dialog remains open. Shared-workspace answers are not available yet. See [workspace answers](features/workspace-answers.md).

## Tool connections (development)

In Settings → Agent connections, **Tools Sthira can use** configures a local MCP server and selected tools; **Apps using Sthira** gives another app scoped access to a project. Choose outbound connections on an Agent request. Every proposed call waits for your review of the server and exact arguments. Review the actual result before continuing; failed or interrupted calls may have external effects and are never retried automatically. See [external tools](features/external-tools.md).

### Recovering a Plan (development builds)

Open **Agent tasks** or **Task controls** on the Plan page. **Stop Plan** keeps your draft. A failed, stopped or interrupted run offers **Retry Plan**, which uses the same page and the original model/template choices. Nothing resumes automatically after the app closes.

If you edited the draft, Plan keeps those edits and leaves generated text under **Generated text · draft unchanged** in the task. Select and copy any useful parts into your page. A retry never treats your later edits as permission to replace them. Older Plan pages made before task tracking retain their saved content but have no reconstructed task history.

## Licence, updates and feedback

Sthira is [MIT licensed](../LICENSE). Email **amanrakesh309@gmail.com** for beta feedback.
The [beta guide](release/beta-guide.md) explains release availability, data flows and the
backup-first manual update/recovery procedure. Never send API keys or your vault as a bug report.
