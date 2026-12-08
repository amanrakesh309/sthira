# Personal page media and voice

## Local images and audio

In an editable saved personal page, type `/image` or `/audio`, or open the inline + block picker and choose Image or Audio. Project pages use the same editor. The file picker opens at the current insertion point. Cancelling or a failed import preserves the typed slash command; a successful import replaces it with the attachment. Import copies the explicitly chosen file into the vault's managed media folder; originals are not modified. PNG, JPEG, WebP and GIF images are bounded to 10 MiB. WAV, MP3, Ogg, WebM and M4A audio is bounded to 20 MiB. Playback depends on the device's installed codecs; an unavailable attachment keeps its saved reference.

Media is addressed by its content hash, with type/size/path validation and no arbitrary local-file URL access. Images render proportionately; audio has native playback controls. Captions use the chosen filename. The files stay with this vault through personal backup/restore. Removing a block leaves its file available for Undo and older revisions. Automatic media deletion and a separate media-library manager are deferred.

Personal backups include up to 64 MiB of managed media within the existing 128 MiB encoded archive bound. Media archives use format version 2, or version 3 when they include a saved personal Home layout; older format-1/2 archives remain readable. Unsupported or corrupt media makes backup fail visibly; it never creates a partial archive while silently excluding managed files. A standalone Markdown export retains Sthira media references; use a personal backup when moving the files to another supported installation. Personal automatic sync and shared-workspace media upload are not implemented.

## Development voice setup

Dictation controls are development features pending real runtime, microphone and platform acceptance. Capture, editing and adding an existing image/audio file need no speech runtime.

Dictation uses a Whisper CPU runtime linked into the desktop app. Open **Settings → Speech input** or **Dictate → Offline speech setup**, then download the managed English pack (about 142 MiB) or choose a compatible local GGML `.bin` file. No terminal installation is required. Download, cancellation, retry and removal are explicit; size and SHA-256 are checked before activation. See [English speech setup](english-speech.md). Models are device-specific and excluded from personal backups. Sthira never substitutes a cloud transcription API.

Opening Dictate does not start the microphone. Start recording requests microphone access explicitly; Stop ends it, and recording stops automatically after one minute. Close/error/cancel releases capture resources. You can insert the recording as local WAV audio, or choose an existing short audio file (up to 6 MiB and two minutes) for transcription. Sthira prepares bounded mono 16 kHz PCM input for the native runtime. Review and correct the transcript before Insert reviewed text; no transcript automatically becomes a saved page. A failed/cancelled request or a changed/reset page cannot insert a late response into another document.

Speech input is reusable: the dictation dialog returns reviewed text to its host through an explicit insertion callback. The page editor is the current entry point; other input hosts can supply their own destination label and insertion behavior, without an audio-attachment action. Inserting text does not submit a prompt or start a workflow. Read aloud/text-to-speech has been removed. Confirmed app/window close still cancels active transcription.

## Context and limits

Adding media does not enable automatic image/audio analysis or send file bytes to a model. Existing AI workflows consume saved page text; insert a reviewed transcript when its words should become source material. Model-generated speech recognition can be inaccurate and remains reviewable.

The current implementation is personal/local. Project cover customization, shared media hosting, automatic device synchronization, bulk attachment export, streaming dictation and cloud speech providers are separate work. Browser previews do not persist attachments. Runtime/process fixtures and the opt-in public-speech fixture check remain separate from actual microphone participation. Isolated native Apple-silicon macOS checks now exercise one external microphone: explicit Start/Stop, cancellation/device release, local transcription, review, explicit insertion and Undo. Transcription Stop and an unavailable-model failure preserve review text and page content; explicit retry succeeds. Recognition errors were observed, so broader hardware/audio quality, native OS permission recovery, scaling and assistive-technology acceptance remain open. See the [speech verification boundary](english-speech.md#verification-boundary).
