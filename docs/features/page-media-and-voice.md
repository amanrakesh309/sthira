# Personal page media and voice

## Local images and audio

In an editable saved personal page, use Image or Audio beside formatting. Project pages use the same editor. Import copies the explicitly chosen file into the vault's managed media folder; originals are not modified. PNG, JPEG, WebP and GIF images are bounded to 10 MiB. WAV, MP3, Ogg, WebM and M4A audio is bounded to 20 MiB. Playback depends on the device's installed codecs; an unavailable attachment keeps its saved reference.

Media is addressed by its content hash, with type/size/path validation and no arbitrary local-file URL access. Images render proportionately; audio has native playback controls. Captions use the chosen filename. The files stay with this vault through personal backup/restore. Removing a block leaves its file available for Undo and older revisions. Automatic media deletion and a separate media-library manager are deferred.

Personal backups include up to 64 MiB of managed media within the existing 128 MiB encoded archive bound. Media archives use format version 2; older text-only format-1 archives remain readable. Unsupported or corrupt media makes backup fail visibly; it never creates a partial archive while silently excluding managed files. A standalone Markdown export retains Sthira media references; use a personal backup when moving the files to another supported installation. Personal automatic sync and shared-workspace media upload are not implemented.

## Development voice setup

Voice controls are development features pending real runtime, microphone and platform acceptance. Capture, editing and adding an existing image/audio file need no speech runtime.

Dictation uses the local [whisper.cpp command-line runtime](https://github.com/ggml-org/whisper.cpp) and a Whisper GGML `.bin` model. Install `whisper-cli` in `/usr/bin`, `/usr/local/bin`, or `/opt/homebrew/bin` using the upstream installation instructions for your system. Then open a personal page → Dictate → Choose local model. The native picker selects an existing local model file; it neither downloads nor uploads the model. Model selection is device-specific and excluded from personal backups. The runtime must be available independently on each device. Sthira does not install a runtime or silently substitute a cloud API.

Opening Dictate does not start the microphone. Start recording requests microphone access explicitly; Stop ends it, and recording stops automatically after one minute. Close/error/cancel releases capture resources. You can insert the recording as local WAV audio, or choose an existing short audio file (up to 6 MiB and two minutes) for transcription. Sthira prepares bounded mono 16 kHz PCM input for the native runtime. Review and correct the transcript before Insert reviewed text; no transcript automatically becomes a saved page. A failed/cancelled request or a changed/reset page cannot insert a late response into another document.

Read aloud uses selected text, or the current page text when there is no selection, up to 24,000 UTF-8 bytes. Linux uses the local Speech Dispatcher service; macOS uses the system `say` voice. Stop cancels Sthira's own client/process and does not cancel another application's screen reader. Confirmed app/window close requests a stop before exit. Voice quality, language availability, accessibility speech interaction, microphone permissions and Mac signing/entitlements require native acceptance on each advertised platform.

## Context and limits

Adding media does not enable automatic image/audio analysis or send file bytes to a model. Existing AI workflows consume saved page text; insert a reviewed transcript when its words should become source material. Model-generated speech recognition can be inaccurate and remains reviewable.

The current implementation is personal/local. Project cover customization, shared media hosting, automatic device synchronization, bulk attachment export, streaming dictation and cloud speech providers are separate work. Browser previews do not persist attachments. The Linux native adapter can be checked with synthetic media and local protocol/process fixtures; those do not establish real-model transcription or microphone/hardware quality. macOS interactive media and voice acceptance remains open.
