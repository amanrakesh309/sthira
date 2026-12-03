# Personal page media and voice

## Local images and audio

In an editable saved personal page, type `/image` or `/audio`, or open the inline + block picker and choose Image or Audio. Project pages use the same editor. The file picker opens at the current insertion point. Cancelling or a failed import preserves the typed slash command; a successful import replaces it with the attachment. Import copies the explicitly chosen file into the vault's managed media folder; originals are not modified. PNG, JPEG, WebP and GIF images are bounded to 10 MiB. WAV, MP3, Ogg, WebM and M4A audio is bounded to 20 MiB. Playback depends on the device's installed codecs; an unavailable attachment keeps its saved reference.

Media is addressed by its content hash, with type/size/path validation and no arbitrary local-file URL access. Images render proportionately; audio has native playback controls. Captions use the chosen filename. The files stay with this vault through personal backup/restore. Removing a block leaves its file available for Undo and older revisions. Automatic media deletion and a separate media-library manager are deferred.

Personal backups include up to 64 MiB of managed media within the existing 128 MiB encoded archive bound. Media archives use format version 2, or version 3 when they include a saved personal Home layout; older format-1/2 archives remain readable. Unsupported or corrupt media makes backup fail visibly; it never creates a partial archive while silently excluding managed files. A standalone Markdown export retains Sthira media references; use a personal backup when moving the files to another supported installation. Personal automatic sync and shared-workspace media upload are not implemented.

## Development voice setup

Dictation controls are development features pending real runtime, microphone and platform acceptance. Capture, editing and adding an existing image/audio file need no speech runtime.

Dictation uses the local [whisper.cpp command-line runtime](https://github.com/ggml-org/whisper.cpp) and a Whisper GGML `.bin` model. Install an executable `whisper-cli` in `/usr/bin`, `/usr/local/bin`, `/opt/homebrew/bin`, or `~/.local/bin` (Linux also checks its user executable directory) using the upstream installation instructions for your system. Then open a personal page → Dictate → Choose local model. The native picker selects an existing local model file; it neither downloads nor uploads the model. Model selection is device-specific and excluded from personal backups. The runtime must be available independently on each device. Sthira does not install a runtime or silently substitute a cloud API.

Opening Dictate does not start the microphone. Start recording requests microphone access explicitly; Stop ends it, and recording stops automatically after one minute. Close/error/cancel releases capture resources. You can insert the recording as local WAV audio, or choose an existing short audio file (up to 6 MiB and two minutes) for transcription. Sthira prepares bounded mono 16 kHz PCM input for the native runtime. Review and correct the transcript before Insert reviewed text; no transcript automatically becomes a saved page. A failed/cancelled request or a changed/reset page cannot insert a late response into another document.

Speech input is reusable: the dictation dialog returns reviewed text to its host through an explicit insertion callback. The page editor is the current entry point; other input hosts can supply their own destination label and insertion behavior, without an audio-attachment action. Inserting text does not submit a prompt or start a workflow. Read aloud/text-to-speech has been removed. Confirmed app/window close still cancels active transcription.

## Context and limits

Adding media does not enable automatic image/audio analysis or send file bytes to a model. Existing AI workflows consume saved page text; insert a reviewed transcript when its words should become source material. Model-generated speech recognition can be inaccurate and remains reviewable.

The current implementation is personal/local. Project cover customization, shared media hosting, automatic device synchronization, bulk attachment export, streaming dictation and cloud speech providers are separate work. Browser previews do not persist attachments. The local dictation adapter can be checked with synthetic media and process fixtures; those do not establish real-model transcription or microphone/hardware quality. macOS interactive media and voice acceptance remains open.
