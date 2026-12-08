import {act, fireEvent, render, screen, waitFor} from '@testing-library/react';
import {afterEach, beforeEach, expect, it, vi} from 'vitest';
import {useRef, useState} from 'react';
import {HomeView} from '../components/HomeView';
import {UniversalInputBar} from '../components/UniversalInputBar';

const invoke = vi.hoisted(() => vi.fn());
vi.mock('@tauri-apps/api/core', () => ({invoke, Channel: class { onmessage = () => {}; }}));
let finish: (value: string) => void, fail: (error: Error) => void;
let trackStop = vi.fn<() => void>();
let getUserMedia = vi.fn<() => Promise<MediaStream>>();
let processor: {onaudioprocess: ((event: any) => void) | null; connect: () => void; disconnect: () => void};
class AudioFixture {
  sampleRate = 16000; destination = {};
  async resume() {} async close() {}
  createMediaStreamSource() { return {connect: () => {}, disconnect: () => {}}; }
  createScriptProcessor() { processor = {onaudioprocess: null, connect: () => {}, disconnect: () => {}}; return processor; }
  createGain() { return {gain: {value: 1}, connect: () => {}, disconnect: () => {}}; }
}
const input = () => screen.getByRole('textbox', {name: 'Your thought or question'}) as HTMLTextAreaElement;
beforeEach(() => {
  vi.stubEnv('VITE_DEV_FLOATING_DICTATION', '1'); vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '');
  trackStop = vi.fn<() => void>();
  getUserMedia = vi.fn(async () => ({getTracks: () => [{stop: trackStop}]}) as unknown as MediaStream);
  Object.defineProperty(navigator, 'mediaDevices', {configurable: true, value: {getUserMedia}});
  vi.stubGlobal('AudioContext', AudioFixture);
  invoke.mockReset().mockImplementation(async command => {
    if (command === 'cmd_get_provider_catalog') return [];
    if (command === 'cmd_speech_status') return {dictationRuntime: true, dictationModel: true};
    if (command === 'cmd_speech_pack_status') return {installed: false, downloading: false, downloadedBytes: 0, totalBytes: 147964211, modelName: 'base.en'};
    if (command === 'cmd_transcribe') return new Promise<string>((resolve, reject) => {finish = resolve; fail = reject;});
    return null;
  });
});
afterEach(() => {vi.useRealTimers(); vi.unstubAllGlobals(); vi.unstubAllEnvs();});
async function listen() {
  fireEvent.click(screen.getByRole('button', {name: 'Start dictation'}));
  await screen.findByRole('button', {name: 'Stop recording'});
  act(() => processor.onaudioprocess?.({inputBuffer: {getChannelData: () => new Float32Array(16000).fill(.2)}}));
}
async function transcribe() {
  await listen(); fireEvent.click(screen.getByRole('button', {name: 'Stop recording'}));
  await screen.findByRole('button', {name: 'Stop transcription'});
}
function noWorkflow() {
  expect(invoke.mock.calls.some(([name]) => ['cmd_create_page', 'cmd_save_artifact', 'cmd_ask_workspace', 'cmd_route_input', 'cmd_route_input_steered', 'cmd_stream_adaptive_run', 'cmd_execute_plan_action'].includes(name))).toBe(false);
}

it('keeps the Home mic idle and Capture unchanged until explicitly started', () => {
  render(<UniversalInputBar initialInputVal="Keep my thought."/>);
  expect(screen.getByRole('button', {name: 'Start dictation'})).toBeEnabled();
  expect(screen.getByRole('button', {name: 'Workflow: Capture'})).toBeVisible();
  expect(input()).toHaveValue('Keep my thought.');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(screen.queryByRole('meter', {name: 'Microphone input level'})).not.toBeInTheDocument();
  expect(invoke.mock.calls.some(([name]) => name === 'cmd_speech_status' || name === 'cmd_arm_microphone')).toBe(false);
  noWorkflow();
});
it('turns the same mic into Stop and shows capture only while recording', async () => {
  render(<UniversalInputBar/>);
  const mic = screen.getByRole('button', {name: 'Start dictation'});
  fireEvent.click(mic); await screen.findByRole('button', {name: 'Stop recording'});
  expect(screen.getByRole('button', {name: 'Stop recording'})).toBe(mic);
  const level = screen.getByRole('meter', {name: 'Microphone input level'});
  expect(level).toBeVisible(); expect(level).toHaveAttribute('aria-valuenow', '0');
  act(() => processor.onaudioprocess?.({inputBuffer: {getChannelData: () => new Float32Array(16000).fill(.2)}}));
  expect(level).toHaveAttribute('aria-valuenow', '20');
  expect(screen.queryByLabelText('Review transcript')).not.toBeInTheDocument();
  fireEvent.click(mic); await screen.findByRole('button', {name: 'Stop transcription'});
  expect(screen.queryByRole('meter', {name: 'Microphone input level'})).not.toBeInTheDocument();
  expect(trackStop).toHaveBeenCalledOnce(); noWorkflow();
});
it('automatically adds completed speech at the captured Home caret without a review or submit step', async () => {
  const draft = vi.fn();
  render(<UniversalInputBar initialInputVal="Keep this draft." onDraftChange={draft}/>);
  input().setSelectionRange(4, 4); await transcribe();
  expect(input()).toHaveValue('Keep this draft.');
  await act(async () => finish(' voice'));
  expect(input()).toHaveValue('Keep voice this draft.');
  expect(screen.getByRole('button', {name: 'Start dictation'})).toBeEnabled();
  expect(screen.getByRole('button', {name: 'Submit input'})).toBeEnabled();
  expect(screen.queryByLabelText('Review transcript')).not.toBeInTheDocument();
  expect(screen.queryByRole('button', {name: 'Insert reviewed text'})).not.toBeInTheDocument();
  await waitFor(() => expect(draft).toHaveBeenLastCalledWith('Keep voice this draft.', 'capture', undefined, expect.any(Object)));
  noWorkflow();
});
it('does not move a newer typing caret when a deferred speech-insertion frame arrives', async () => {
  const frames: FrameRequestCallback[] = [];
  vi.stubGlobal('requestAnimationFrame', (callback: FrameRequestCallback) => {frames.push(callback); return frames.length;});
  render(<UniversalInputBar initialInputVal="Keep this draft."/>);
  input().setSelectionRange(4, 4); await transcribe(); await act(async () => finish(' voice'));
  expect(input()).toHaveValue('Keep voice this draft.');
  fireEvent.change(input(), {target: {value: 'Keep voice this draft.!'}});
  input().setSelectionRange(23, 23);
  act(() => {for (const frame of frames.splice(0)) frame(0);});
  expect(input()).toHaveValue('Keep voice this draft.!');
  expect(input().selectionStart).toBe(23);
  expect(input().selectionEnd).toBe(23); noWorkflow();
});
it('adds speech after a selected range without replacing the selected Home words', async () => {
  render(<UniversalInputBar initialInputVal="Keep this draft."/>);
  input().setSelectionRange(0, 4); await transcribe(); await act(async () => finish(' voice'));
  expect(input()).toHaveValue('Keep voice this draft.'); noWorkflow();
});
it('keeps the draft when local transcription returns no words', async () => {
  render(<UniversalInputBar initialInputVal="No speech draft."/>); await transcribe();
  await act(async () => finish('   '));
  expect(screen.getByRole('alert')).toBeVisible();
  expect(input()).toHaveValue('No speech draft.');
  expect(screen.getByRole('button', {name: 'Retry dictation'})).toBeEnabled(); noWorkflow();
});
it('preserves newer typing and recovers retained speech at an explicitly chosen cursor', async () => {
  render(<UniversalInputBar initialInputVal="Original draft."/>); await transcribe();
  fireEvent.change(input(), {target: {value: 'Newer draft.'}});
  await act(async () => finish(' Spoken addition.'));
  expect(screen.getByRole('alert')).toHaveTextContent('draft changed');
  expect(input()).toHaveValue('Newer draft.');
  expect(screen.getByLabelText('Recovered transcript')).toHaveValue(' Spoken addition.');
  input().setSelectionRange(12, 12);
  fireEvent.click(screen.getByRole('button', {name: 'Add at current cursor'}));
  expect(input()).toHaveValue('Newer draft. Spoken addition.');
  expect(screen.queryByLabelText('Recovered transcript')).not.toBeInTheDocument();
  noWorkflow();
});
it('cancels recording without changing or submitting the Home draft', async () => {
  render(<UniversalInputBar initialInputVal="Unsent draft."/>); await listen();
  expect(screen.getByRole('button', {name: 'Submit input'})).toBeDisabled();
  fireEvent.keyDown(input(), {key: 'Enter'}); noWorkflow();
  fireEvent.click(screen.getByRole('button', {name: 'Cancel dictation'}));
  expect(trackStop).toHaveBeenCalledOnce();
  expect(input()).toHaveValue('Unsent draft.');
  expect(screen.getByRole('button', {name: 'Submit input'})).toBeEnabled();
  noWorkflow();
});
it('uses Escape on the Stop control to cancel without changing the Home draft', async () => {
  render(<UniversalInputBar initialInputVal="Keyboard draft."/>); await listen();
  const stop = screen.getByRole('button', {name: 'Stop recording'}); stop.focus();
  fireEvent.keyDown(stop, {key: 'Escape'});
  expect(trackStop).toHaveBeenCalledOnce();
  expect(input()).toHaveValue('Keyboard draft.');
  expect(screen.getByRole('button', {name: 'Start dictation'})).toHaveFocus(); noWorkflow();
});
it('retains the Home draft on failure and retries the same captured audio without recording again', async () => {
  render(<UniversalInputBar initialInputVal="Keep Home draft."/>);
  input().setSelectionRange(16, 16); await transcribe();
  await act(async () => fail(new Error('QA speech model unavailable')));
  expect(screen.getByRole('alert')).toHaveTextContent('QA speech model unavailable');
  expect(input()).toHaveValue('Keep Home draft.');
  fireEvent.click(screen.getByRole('button', {name: 'Retry dictation'}));
  await screen.findByRole('button', {name: 'Stop transcription'});
  await act(async () => finish(' Retried speech.'));
  expect(input()).toHaveValue('Keep Home draft. Retried speech.');
  expect(getUserMedia).toHaveBeenCalledOnce(); noWorkflow();
});
it('ignores a late successful transcript after Stop transcription', async () => {
  render(<UniversalInputBar initialInputVal="Keep my draft."/>); await transcribe();
  fireEvent.click(screen.getByRole('button', {name: 'Stop transcription'}));
  await act(async () => finish('Late output that must not be inserted.'));
  expect(input()).toHaveValue('Keep my draft.');
  expect(screen.getByRole('button', {name: 'Retry dictation'})).toBeEnabled();
  noWorkflow();
});
it('ignores a late successful transcript after Cancel dictation', async () => {
  render(<UniversalInputBar initialInputVal="Keep my draft."/>); await transcribe();
  fireEvent.click(screen.getByRole('button', {name: 'Cancel dictation'}));
  await act(async () => finish('Discarded late speech.'));
  expect(input()).toHaveValue('Keep my draft.');
  expect(screen.getByRole('button', {name: 'Start dictation'})).toBeEnabled();
  expect(screen.queryByLabelText('Recovered transcript')).not.toBeInTheDocument();
  noWorkflow();
});
it('cancels pending Home speech on vault reset and cannot insert its late output', async () => {
  render(<UniversalInputBar initialInputVal="Old vault draft."/>); await transcribe();
  act(() => window.dispatchEvent(new Event('sthira:vault-reset')));
  await act(async () => finish('Old vault transcript.'));
  expect(input()).toHaveValue('');
  expect(screen.getByRole('button', {name: 'Start dictation'})).toBeEnabled();
  expect(screen.queryByLabelText('Recovered transcript')).not.toBeInTheDocument();
  expect(invoke).toHaveBeenCalledWith('cmd_cancel_speech', expect.objectContaining({requestId: expect.any(String)}));
  noWorkflow();
});
it('releases the microphone on Home unmount', async () => {
  const view = render(<UniversalInputBar initialInputVal="Navigation draft."/>);
  await listen(); view.unmount(); expect(trackStop).toHaveBeenCalledOnce(); noWorkflow();
});
it('releases late microphone permission after cancellation instead of starting a hidden recording', async () => {
  let allow!: (stream: MediaStream) => void;
  getUserMedia.mockImplementationOnce(() => new Promise(resolve => {allow = resolve;}));
  render(<UniversalInputBar initialInputVal="Keep draft."/>);
  fireEvent.click(screen.getByRole('button', {name: 'Start dictation'}));
  await waitFor(() => expect(allow).toBeTypeOf('function'));
  fireEvent.click(screen.getByRole('button', {name: 'Cancel dictation'}));
  await act(async () => allow({getTracks: () => [{stop: trackStop}]} as unknown as MediaStream));
  expect(trackStop).toHaveBeenCalledOnce();
  expect(screen.getByRole('button', {name: 'Start dictation'})).toBeEnabled();
  expect(input()).toHaveValue('Keep draft.');
  noWorkflow();
});
it('shows missing local setup without capturing or downloading automatically', async () => {
  const original = invoke.getMockImplementation()!;
  invoke.mockImplementation((command, args) => command === 'cmd_speech_status' ? Promise.resolve({dictationRuntime: true, dictationModel: false}) : original(command, args));
  render(<UniversalInputBar initialInputVal="Keep draft."/>);
  fireEvent.click(screen.getByRole('button', {name: 'Start dictation'}));
  expect(await screen.findByRole('button', {name: 'Download English pack'})).toBeVisible();
  expect(getUserMedia).not.toHaveBeenCalled();
  expect(invoke.mock.calls.some(([name]) => name === 'cmd_install_speech_pack' || name === 'cmd_arm_microphone')).toBe(false);
  expect(input()).toHaveValue('Keep draft.'); noWorkflow();
});
it('inserts after the bounded recording limit through the same automatic path', async () => {
  render(<UniversalInputBar initialInputVal="Bounded draft."/>);
  input().setSelectionRange(14, 14); vi.useFakeTimers();
  await act(async () => {fireEvent.click(screen.getByRole('button', {name: 'Start dictation'}));});
  expect(screen.getByRole('button', {name: 'Stop recording'})).toBeVisible();
  act(() => processor.onaudioprocess?.({inputBuffer: {getChannelData: () => new Float32Array(16000).fill(.2)}}));
  await act(async () => {vi.advanceTimersByTime(60_000);});
  expect(screen.getByRole('button', {name: 'Stop transcription'})).toBeEnabled();
  await act(async () => finish(' Auto-stopped speech.'));
  expect(input()).toHaveValue('Bounded draft. Auto-stopped speech.');
  expect(trackStop).toHaveBeenCalledOnce(); noWorkflow();
});
it('keeps the selected AI workflow and source scope while dictation only adds draft text', async () => {
  const original = invoke.getMockImplementation()!;
  invoke.mockImplementation((command, args) => command === 'cmd_get_provider_catalog' ? Promise.resolve([{id: 'qa', display_name: 'QA local', provider_type: 'ollama', base_url: 'http://127.0.0.1:11434', has_api_key: false, is_enabled: true, models: [{id: 'qa-model', provider_id: 'qa', model_identifier: 'qa', display_name: 'QA model', is_enabled: true, is_default: true, context_window: 8192, supports_structured_output: true, web_search_capability: 'unsupported'}]}]) : original(command, args));
  const draft = vi.fn();
  render(<UniversalInputBar initialMode="ask" initialInputVal="Question" initialContext={{modelIds: {ask: 'qa-model'}, sourceProjectId: 'source-project', webSearchEnabled: false}} projects={[{id: 'source-project', name: 'Scoped pages', purpose: '', category: 'Research', item_count: 1, icon_type: 'folder', last_substantive_at: 0}]} onDraftChange={draft}/>);
  input().setSelectionRange(8, 8); await transcribe(); await act(async () => finish(' by voice'));
  expect(input()).toHaveValue('Question by voice');
  expect(screen.getByRole('button', {name: 'Workflow: Ask'})).toBeVisible();
  expect(screen.getByRole('button', {name: /^Sources: Scoped pages/})).toBeVisible();
  await waitFor(() => expect(draft).toHaveBeenLastCalledWith('Question by voice', 'ask', undefined, {modelIds: {ask: 'qa-model'}, sourceProjectId: 'source-project', webSearchEnabled: false}));
  noWorkflow();
});
it.each(['production', 'beta', 'flag off'])('hides Home voice in %s', mode => {
  if (mode === 'production') vi.stubEnv('DEV', false);
  if (mode === 'beta') vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '1');
  if (mode === 'flag off') vi.stubEnv('VITE_DEV_FLOATING_DICTATION', '');
  render(<UniversalInputBar/>);
  expect(screen.queryByRole('button', {name: 'Start dictation'})).not.toBeInTheDocument(); noWorkflow();
});
it('guards Home navigation until active dictation finishes or is cancelled', async () => {
  function Host() {
    const guard = useRef<(() => Promise<boolean>) | null>(null), [away, setAway] = useState(false);
    return <><button onClick={async () => {if (!guard.current || await guard.current()) setAway(true);}}>Visit another screen</button>{away ? <p>Another screen</p> : <HomeView homeState={{projects: [], recent_items: [], loose_captures: []}} onOpenProject={() => {}} onOpenArtifact={() => {}} onOpenCanvas={() => {}} onRefresh={() => {}} onOpenFlow={() => {}} registerBeforeLeave={value => {guard.current = value;}}/>}</>;
  }
  render(<Host/>); await listen(); fireEvent.click(screen.getByRole('button', {name: 'Visit another screen'}));
  await waitFor(() => expect(screen.queryByText('Another screen')).not.toBeInTheDocument());
  expect(screen.getByRole('button', {name: 'Stop recording'})).toBeVisible();
  expect(screen.getByText(/Finish or cancel dictation before leaving/)).toBeVisible();
  fireEvent.click(screen.getByRole('button', {name: 'Cancel dictation'}));
  fireEvent.click(screen.getByRole('button', {name: 'Visit another screen'}));
  expect(await screen.findByText('Another screen')).toBeVisible();
  expect(trackStop).toHaveBeenCalledOnce(); noWorkflow();
});
