# Local English speech input (development)

Sthira links the Whisper CPU runtime into the desktop app. Users do not need to install a CLI or use a terminal. In Settings → Speech input, or Dictation → Offline speech setup, select **Download English pack**. The Whisper base.en model is a one-time 147,964,211-byte download (about 142 MiB). Download progress, cancellation, retry, reinstall and removal are available. You can also choose a compatible local Whisper GGML `.bin` model.

The managed download uses a pinned model revision and SHA-256, checks size before activation, and leaves an existing pack intact on failure or cancellation. Model weights are stored in the app's speech data directory, not in a vault or the source repository. An explicitly chosen local file takes precedence over the managed English pack; removing the managed pack does not delete that other file.

Record or choose audio, transcribe locally, review the text and explicitly insert it. Audio is never sent to the model-download host or an AI provider. Opening setup never records. English is the initial language; other model/language choices will follow demand. The new setup is development-only pending beta review.

## Build and attribution

The pinned `whisper-rs` dependency statically builds its CPU runtime. Builders need a C/C++ toolchain, libclang and CMake; end users do not. CPU execution is used for the initial Mac implementation. Do not assume Metal acceleration or benchmark parity without testing.

Runtime/model upstreams: [whisper-rs](https://codeberg.org/tazz4843/whisper-rs), [whisper.cpp](https://github.com/ggml-org/whisper.cpp), and [OpenAI Whisper](https://github.com/openai/whisper). Preserve their license notices when distributing the runtime/model pack. The managed file is [base.en at the pinned model revision](https://huggingface.co/ggerganov/whisper.cpp/blob/80da2d8bfee42b0e836fc3a9890373e5defc00a6/ggml-base.en.bin), SHA-256 `a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002`.

Debug QA builds can set `STHIRA_QA_SPEECH_DIR` to an isolated temporary directory. Production builds ignore that override. The ignored live speech test requires explicit fixture/pack paths and distinguishes a real model run from mocked UI checks.

## Verification boundary

Isolated native Apple-silicon macOS checks exercise the existing page-editor host with
an external microphone and the pinned English pack. Opening Dictation leaves capture
off; explicit Start/Stop captures speech, and Cancel releases the input device. A
separate read-only CoreAudio check observes idle → active → idle during cancellation.
The real microphone transcript remains editable and requires explicit insertion.
The exercised recognition misheard the product name and some words: this establishes
capture and local inference, not reliable verbatim recognition or general audio quality.

Native checks also exercise download/cancel/retry, pack integrity, local-file selection
and removal of the managed pack without deleting the chosen local model. Active
transcription Stop and a deliberately unavailable QA model preserve review edits;
restoring the model supports an explicit retry. The existing page stays unchanged
until Insert reviewed text, and editor Undo restores its exact previous content.
The bounded public-audio runtime check is separate from actual microphone participation;
its direct native input uses canonical mono 16 kHz PCM WAV, as prepared by the renderer.

All test data, speech models and temporary evidence stay outside owner vaults. No
workflow, provider default, host integration or public-beta eligibility changes follow
from these checks. Device-denied behavior has mocked component coverage; actual OS
permission revocation/recovery, the one-minute cap, other microphones/platforms,
VoiceOver and native scaling remain separately unverified. Home/Ask speech insertion
still needs the existing workflow-integration approval.
