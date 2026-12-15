import {pcmToWav} from './speechAudio';

export interface MicrophoneRecording { stop: () => Promise<Uint8Array>; }
/** Shared local capture for page dictation and the existing audio review host. */
export async function recordMicrophone(signal: AbortSignal, onLevel?: (rms: number) => void): Promise<MicrophoneRecording> {
  let stream: MediaStream | undefined;
  let context: AudioContext | undefined;
  let source: MediaStreamAudioSourceNode | undefined;
  let processor: ScriptProcessorNode | undefined;
  let silent: GainNode | undefined;
  let released = false;
  const release = () => {
    if (released) return;
    released = true;
    if (processor) processor.onaudioprocess = null;
    source?.disconnect(); processor?.disconnect(); silent?.disconnect();
    stream?.getTracks().forEach(track => track.stop());
    if (context) void context.close().catch(() => {});
    signal.removeEventListener('abort', release);
  };
  const check = () => { if (signal.aborted) throw new Error('Recording cancelled.'); };
  try {
    check();
    stream = await navigator.mediaDevices.getUserMedia({audio: true, video: false});
    // Permission can resolve after cancellation, before the abort listener exists.
    check();
    signal.addEventListener('abort', release, {once: true});
    context = new AudioContext();
    await context.resume(); check();
    source = context.createMediaStreamSource(stream);
    processor = context.createScriptProcessor(4096, 1, 1);
    silent = context.createGain(); silent.gain.value = 0;
    const chunks: Float32Array[] = [];
    let length = 0;
    const rate = context.sampleRate;
    processor.onaudioprocess = event => {
      const remaining = rate * 60 - length;
      if (remaining <= 0) return;
      const chunk = new Float32Array(event.inputBuffer.getChannelData(0).slice(0, remaining));
      chunks.push(chunk); length += chunk.length;
      if (onLevel && chunk.length) {
        let energy = 0; for (const sample of chunk) energy += sample * sample;
        onLevel(Math.min(1, Math.sqrt(energy / chunk.length)));
      }
    };
    source.connect(processor); processor.connect(silent); silent.connect(context.destination);
    let result: Promise<Uint8Array> | undefined;
    return {stop: () => result ??= (async () => {
      check(); release();
      const samples = new Float32Array(length);
      let offset = 0;
      for (const chunk of chunks) { samples.set(chunk, offset); offset += chunk.length; }
      return pcmToWav(samples, rate);
    })()};
  } catch (error) { release(); throw error; }
}
