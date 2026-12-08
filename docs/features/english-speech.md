# Local English speech input (development)

Sthira links the Whisper CPU runtime into the desktop app. Users do not need to install a CLI or use a terminal. In Settings → Speech input, or Dictation → Offline speech setup, select **Download English pack**. The Whisper base.en model is a one-time 147,964,211-byte download (about 142 MiB). Download progress, cancellation, retry, reinstall and removal are available. You can also choose a compatible local Whisper GGML `.bin` model.

The managed download uses a pinned model revision and SHA-256, checks size before activation, and leaves an existing pack intact on failure or cancellation. Model weights are stored in the app's speech data directory, not in a vault or the source repository. An explicitly chosen local file takes precedence over the managed English pack; removing the managed pack does not delete that other file.

Page dictation records or chooses audio, transcribes locally, then offers review and explicit insertion. Home dictation uses the direct-to-composer flow below. Audio is never sent to the model-download host or an AI provider. Opening setup never records. English is the initial language; other model/language choices will follow demand. The new setup is development-only pending beta review.

## Language and signal limits

The managed base.en pack is English-only, and the embedded desktop decoder explicitly
selects English. Hindi and mixed Hindi/English speech are not supported recognition
paths. Choosing a multilingual local file alone does not change that decoder setting.
The owner chose to keep English-only for now: [WI4a multilingual speech selection](../workspace-intelligence-plan.md)
is deferred, and no multilingual QA model download is authorized.

Signal preparation uses bounded checks for sustained varying audio, not validated
voice activity detection or a guarantee that audible sound contains speech. Silence,
constant device offset, short clicks and known non-speech placeholders need honest
failure states. Quiet boundary handling has source-free and real-model English fixture
checks, but those do not certify microphone recognition or general noise rejection.

## Floating page dictation

The owner-approved page flow requires a development renderer with
`VITE_DEV_FLOATING_DICTATION=1`; production and public beta cannot enable it through
that flag. The native speech APIs and local Whisper runtime are reused. A saved
editable personal page shows one idle mic in its lower-right document area. Clicking
it checks local readiness and explicitly starts recording. Stop automatically ends
capture and transcribes; no separate Transcribe action is needed for a recording.
The one-minute recording limit uses the same Stop path. This is bounded batch
transcription after Stop, not live text while speaking.

Review stays in a nonmodal panel while the single rich editor remains usable.
Insert is explicit and undoable. Retry keeps the captured audio and review text on
failure; stopping transcription ignores even a late successful result. Discard or
Escape within the panel releases capture, cancels pending work and returns focus to
the mic. No recording starts on page open or after setup/download completes.

Page actions → Dictate opens the same inline panel without recording. Audio file &
setup retains explicit file transcription and optional audio insertion. Missing
configuration shows the existing local-pack setup without an automatic download.
The original page/caret snapshot remains authoritative: a newer page edit refuses
insertion and preserves both drafts. Choose a position in the page, explicitly use
**Use current cursor**, then separately choose **Insert reviewed text** to recover.
Other legacy input hosts retain their existing behavior.

## Home composer dictation

The owner-approved Home flow uses the same development flag and local speech APIs.
The idle mic beside Submit explicitly starts recording, then becomes the Stop button.
A compact waveform reflects the actual captured input level. Stop ends capture,
transcribes locally and adds the words at the captured composer cursor automatically.
There is no separate review window, ordinary review textarea or Insert step. Correct
recognition errors directly in the main composer. This remains bounded batch
transcription after Stop, not live words while speaking; the one-minute limit uses
that same Stop path. Reduced motion retains a clear recording/processing indicator.

Dictation preserves the selected workflow, model and source scope. It never submits
Capture, Ask, Research, Plan or Draft. The speech model is separate from generation;
Capture still needs no generation model. Opening Home starts no capture, download or
transcription. Missing speech configuration opens inline setup only after the mic
is selected; setup completion does not start recording automatically.

Newer typing refuses stale automatic insertion and retains the recovered transcript
inline. An explicit **Add at current cursor** action recaptures the insertion basis
and adds those words without replacing the newer draft. This recovery is exceptional;
ordinary successful dictation needs only mic and Stop. Failure retains captured audio
for **Retry dictation** or **Cancel dictation**. Cancellation, reset and teardown
release capture, cancel pending speech and ignore late results. Submit is paused and
Home navigation/close and Settings entry are guarded while dictation or recovery
remains active, so layout edits cannot remove the active speech host.

Inserted words use Home's existing session draft retention. Uninserted audio and
recovery text are transient, not crash/restart recovery. The page editor's Undo
guarantee does not certify native textarea Undo for Home insertion. The page editor
keeps its separate review-and-Insert flow.

## Build and attribution

The pinned `whisper-rs` dependency statically builds its CPU runtime. Builders need a C/C++ toolchain, libclang and CMake; end users do not. CPU execution is used for the initial Mac implementation. Do not assume Metal acceleration or benchmark parity without testing.

Runtime/model upstreams: [whisper-rs](https://codeberg.org/tazz4843/whisper-rs), [whisper.cpp](https://github.com/ggml-org/whisper.cpp), and [OpenAI Whisper](https://github.com/openai/whisper). Preserve their license notices when distributing the runtime/model pack. The managed file is [base.en at the pinned model revision](https://huggingface.co/ggerganov/whisper.cpp/blob/80da2d8bfee42b0e836fc3a9890373e5defc00a6/ggml-base.en.bin), SHA-256 `a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002`.

Debug QA builds can set `STHIRA_QA_SPEECH_DIR` to an isolated temporary directory. Production builds ignore that override. The ignored live speech test requires explicit fixture/pack paths and distinguishes a real model run from mocked UI checks.

## Verification boundary

Isolated native Apple-silicon macOS checks exercise the existing page-editor host with
an external microphone and the pinned English pack. Opening a page or its Page actions
panel leaves capture off; the floating mic is an explicit Start. Stop automatically
transcribes locally, and Discard releases the input device. A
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

Fresh native checks of the floating flow cover automatic transcription after Stop,
recording/transcription cancellation, retained review text on model failure, explicit
retry, stale-insertion refusal, explicit cursor recovery and Undo. The exercised
1100×800 and 900×768 light/dark states keep the inline actions reachable. Native Tab
and Escape checks are separate from component regressions for late permission, late
results, unmount, caret focus and the fake-clock recording limit.

Earlier Home native QA at 900×768 exercised the previous separate review-and-Insert
flow: explicit recording, Discard, automatic transcription on Stop, no-speech failure,
public-audio fixture review, stale-draft refusal, explicit cursor recovery, insertion
without submit, guarded navigation and retained inserted drafts after navigation.
Those light/dark review checks do not verify the newly approved direct-to-composer
flow. That Home microphone capture used ambient audio rather than a prescribed spoken
sentence; a nonempty ambient transcript is not accuracy evidence. The earlier brief
native fixture finished before transcription Stop could be activated, so that
Home-specific cancellation assertion was not a native pass.

Component regressions cover the simplified Home toggle, measured input level,
automatic captured-cursor insertion, selected-word preservation, stale-result recovery,
late cancellation, retry, reset, unmount and the newer-typing caret guard. Native
900×768 light/dark checks exercise the inline recording/Stop controls, Cancel,
no-speech failure/retry with the original draft retained, guarded navigation and
direct composer output retained after navigation.

The repaired signal preparation has source-free checks and real-model English
fixtures, including a quiet-leading-word fixture recognized by the final native QA
binary. On that binary, page transcription Stop and missing-model failure/retry
preserve the page and review drafts. Home preparation/active recording cancellation,
manual Stop and no-speech Retry retain the composer draft. One participated English
microphone transcript was confirmed by the owner; the words were added at the captured
cursor without replacing the original text or submitting it. Recording had already
ended when that spoken result was inspected; manual Stop was exercised separately.
This establishes one bounded English capture/inference/insertion journey, not general
verbatim accuracy. Hindi/mixed-language recognition remains outside the current
English-only configuration. Native Home stale-result recovery,
model-failure retry, transcription Stop and reduced-motion execution remain separate
from component or source coverage. Earlier page and Home-review results are not
direct-flow evidence.

All test data, speech models and temporary evidence stay outside owner vaults. The
owner approved page and Home speech flows; provider defaults, other host integrations
and public-beta eligibility stay unchanged. Device-denied behavior has mocked component coverage; actual OS
permission revocation/recovery, actual one-minute-cap timing, other microphones/platforms,
VoiceOver and native scaling remain separately unverified. Home composer integration
is separately approved; additional input hosts still require workflow approval.
