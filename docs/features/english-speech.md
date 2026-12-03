# Local English speech input (development)

Sthira links the Whisper CPU runtime into the desktop app. Users do not need to install a CLI or use a terminal. In Settings → Speech input, or Dictation → Offline speech setup, select **Download English pack**. The Whisper base.en model is a one-time 147,964,211-byte download (about 142 MiB). Download progress, cancellation, retry, reinstall and removal are available. You can also choose a compatible local Whisper GGML `.bin` model.

The managed download uses a pinned model revision and SHA-256, checks size before activation, and leaves an existing pack intact on failure or cancellation. Model weights are stored in the app's speech data directory, not in a vault or the source repository. An explicitly chosen local file takes precedence over the managed English pack; removing the managed pack does not delete that other file.

Record or choose audio, transcribe locally, review the text and explicitly insert it. Audio is never sent to the model-download host or an AI provider. Opening setup never records. English is the initial language; other model/language choices will follow demand. The new setup is development-only pending beta review.

## Build and attribution

The pinned `whisper-rs` dependency statically builds its CPU runtime. Builders need a C/C++ toolchain, libclang and CMake; end users do not. CPU execution is used for the initial Mac implementation. Do not assume Metal acceleration or benchmark parity without testing.

Runtime/model upstreams: [whisper-rs](https://codeberg.org/tazz4843/whisper-rs), [whisper.cpp](https://github.com/ggml-org/whisper.cpp), and [OpenAI Whisper](https://github.com/openai/whisper). Preserve their license notices when distributing the runtime/model pack. The managed file is [base.en at the pinned model revision](https://huggingface.co/ggerganov/whisper.cpp/blob/80da2d8bfee42b0e836fc3a9890373e5defc00a6/ggml-base.en.bin), SHA-256 `a03779c86df3323075f5e796cb2ce5029f00ec8869eee3fdfb897afe36c6d002`.

Debug QA builds can set `STHIRA_QA_SPEECH_DIR` to an isolated temporary directory. Production builds ignore that override. The ignored live speech test requires explicit fixture/pack paths and distinguishes a real model run from mocked UI checks.
