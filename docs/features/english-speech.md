# Local English speech input (development)

Sthira links the Whisper CPU runtime into the desktop app. Users do not need to install a CLI or use a terminal. In Settings → Speech input, or the secondary Page actions → Audio file & speech setup… tools, select **Download English pack**. The Whisper base.en model is a one-time 147,964,211-byte download (about 142 MiB). Download progress, cancellation, retry, reinstall and removal are available. You can also choose a compatible local Whisper GGML `.bin` model.

The managed download uses a pinned model revision and SHA-256, checks size before activation, and leaves an existing pack intact on failure or cancellation. Model weights are stored in the app's speech data directory, not in a vault or the source repository. An explicitly chosen local file takes precedence over the managed English pack; removing the managed pack does not delete that other file.

The owner-approved page and Home mic flows transcribe locally after Stop and add words at the captured cursor. Correct words in the page or composer directly. Optional audio-file tools retain review and explicit insertion. Audio is never sent to the model-download host or an AI provider. Opening setup never records. English is the initial language; other model/language choices will follow demand. The new setup is development-only pending beta review.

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

## Direct page dictation

The owner-approved page and Home flows require a development renderer with
`VITE_DEV_FLOATING_DICTATION=1`; production and public beta cannot enable them through
that flag. Both reuse the shared direct-input control, native speech APIs and local
Whisper runtime. A saved editable personal page shows one persistent idle mic at the
lower right of its document area. Clicking it checks local readiness and explicitly
starts recording; the same button becomes Stop. A compact waveform reflects actual
captured input levels. Stop ends capture, transcribes locally and adds the words at
the captured editor caret automatically, with no ordinary review panel or Insert step.
The owner corrects recognition errors in the single rich editor. The one-minute limit
uses the same Stop path. This is bounded batch transcription after Stop, not live words
while speaking.

Capture the document and caret before recording; preserve selected text rather than
replace it. A changed, reset or different page refuses late insertion and retains the
recovered transcript inline. **Add at current cursor** explicitly captures a new basis
and inserts it without replacing newer edits. A successful page insertion uses the
existing editor save path and its own Undo boundary. Failure retains audio for
**Retry dictation** or **Cancel dictation**. Cancellation and teardown release capture,
cancel pending speech and ignore late results. Guard page navigation while dictation
or recovery is active. Opening a page never records; missing setup appears inline only
after the mic is selected, and completing setup does not start recording.

Optional file transcription, recording-as-audio insertion and the legacy reviewed-text
path remain secondary under **Page actions → Audio file & speech setup…**. That entry
opens the existing review/setup tools without starting recording, with their floating
launcher hidden; the direct mic is hidden while these secondary tools are open.
Reviewed insertion and stale **Use current cursor** recovery remain
explicit inside those tools. They are not the ordinary mic flow. Other legacy input
hosts retain their existing behavior; downloads remain explicit.

## Home composer dictation

The owner-approved Home flow uses the same development flag and local speech APIs.
The idle mic beside Submit explicitly starts recording, then becomes the Stop button.
A compact waveform reflects the actual captured input level. Stop ends capture,
transcribes locally and adds the words at the captured composer cursor automatically.
There is no separate review window, ordinary review textarea or Insert step. Correct
recognition errors directly in the main composer. This remains bounded batch
transcription after Stop, not live words while speaking; the one-minute limit uses
that same Stop path. Reduced motion retains a clear recording/processing indicator.

For combined development QA, set `VITE_DEV_FLOATING_DICTATION=1` in the Vite
renderer process alongside the Agent experiment flags. The Agent flags and native
launcher settings do not enable page or Home dictation. Restart Vite after changing its
environment.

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
guarantee does not certify native textarea Undo for Home insertion. Ordinary page
dictation now shares this direct-input presentation; secondary audio-file tools keep
their reviewed insertion path.

## Build and attribution

The pinned `whisper-rs` dependency statically builds its CPU runtime. Builders need a C/C++ toolchain, libclang and CMake; end users do not. CPU execution is used for the initial Mac implementation. Do not assume Metal acceleration or benchmark parity without testing.

Runtime/model upstreams: [whisper-rs](https://codeberg.org/tazz4843/whisper-rs), [whisper.cpp](https://github.com/ggml-org/whisper.cpp), and [OpenAI Whisper](https://github.com/openai/whisper). Preserve their license notices when distributing the runtime/model pack. The managed file is [base.en at the pinned model revision](https://huggingface.co/ggerganov/whisper.cpp/blob/80da2d8bfee42b0e836fc3a9890373e5defc00a6/ggml-base.en.bin), SHA-256 `a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002`.

Debug QA builds can set `STHIRA_QA_SPEECH_DIR` to an isolated temporary directory. Production builds ignore that override. The ignored live speech test requires explicit fixture/pack paths and distinguishes a real model run from mocked UI checks.

## Verification boundary

Earlier isolated native Apple-silicon macOS checks exercised the reviewed page-editor host with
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

Earlier native checks of the floating review flow covered automatic transcription after Stop,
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
binary. Before the direct-page change, page transcription Stop and missing-model
failure/retry preserved the page and review drafts. Home preparation/active recording cancellation,
manual Stop and no-speech Retry retain the composer draft. One participated English
microphone transcript was confirmed by the owner; the words were added at the captured
cursor without replacing the original text or submitting it. Recording had already
ended when that spoken result was inspected; manual Stop was exercised separately.
This establishes one bounded English capture/inference/insertion journey, not general
verbatim accuracy. Hindi/mixed-language recognition remains outside the current
English-only configuration. At that stage, native Home stale-result recovery,
model-failure retry, transcription Stop and reduced-motion execution remained separate
from component or source coverage. Earlier page and Home-review results are not
direct-flow evidence.

Fresh isolated native Apple-silicon QA of the direct page flow at 900×768 in light
and dark themes shows one idle mic, the same control becoming Stop and actual
input-level feedback without an ordinary review panel. The owner confirmed one English
microphone transcript and personally pressed Stop; the words were added after the
existing text automatically. One editor Undo removed only the inserted speech, and
Redo restored it. Active-recording Cancel returned to idle with the page unchanged;
Home navigation was blocked while recording.

A deliberately unavailable copied QA model caused Stop to retain the page and offer
Retry. Restoring that model and choosing Retry transcribed the same captured audio
without another recording; one Undo removed only the retry insertion. That ambient
retry transcript was not owner-confirmed and is not recognition-quality evidence.
The secondary Audio file & speech setup… tools opened without capture, hid the direct
mic while open and restored focus to it on Discard.

Earlier native attempts reached Stop transcription after inference had finished.
A subsequent fresh isolated native Apple-silicon run exercised both direct page and
Home hosts at 1000×800 in light theme with a controlled public-speech MediaStream,
unchanged renderer PCM preparation and real local base.en inference. The capture
fixture replaced the device input only; it introduced no IPC response delay and left
native invocation unchanged. This is native GUI and real-model evidence, separate
from physical-microphone or OS-permission acceptance.

Rapid activation of the same mic control stopped recording and then transcription
within the processing window. Both hosts retained the exact original draft, showed
Transcription stopped and offered Retry. Retry used the retained audio without another
capture and inserted recognized speech only then. Typing during recording refused
stale automatic insertion, kept the newer draft and exposed an editable recovered
transcript. Add at current cursor inserted it explicitly. Selecting words before
recording preserved those words and inserted after the selection, before the following
text. Page Undo removed only the speech insertion, including after recovery and Retry.
Home never submitted a page. Final page content was saved in the isolated QA vault.
These checks establish the observed Stop/recovery effects, not the decoder's exact
CPU termination time or general recognition accuracy.

Initial fixture failures and attempts that missed the processing window remain with
the temporary evidence. Deterministic component and native speech regressions are
separate layers. 125% scaling, VoiceOver, OS permission revocation/recovery and other
hardware were not exercised by this run. Home model-failure retry, reduced-motion
execution and native textarea Undo also retain their separate acceptance gaps.

All test data, speech models and temporary evidence stay outside owner vaults. The
owner approved page and Home speech flows; provider defaults, other host integrations
and public-beta eligibility stay unchanged. Device-denied behavior has mocked component coverage; actual OS
permission revocation/recovery, actual one-minute-cap timing, other microphones/platforms,
VoiceOver and native scaling remain separately unverified. Home composer integration
is separately approved; additional input hosts still require workflow approval.
