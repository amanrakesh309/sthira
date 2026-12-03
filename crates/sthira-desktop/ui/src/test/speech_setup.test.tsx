import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import { SpeechSetup } from '../components/SpeechSetup';
const mock = vi.hoisted(() => ({ invoke: vi.fn(), native:true }));
vi.mock('../api/ipc',()=>({get isTauri(){return mock.native;}}));
vi.mock('@tauri-apps/api/core', () => ({ invoke: mock.invoke }));
beforeEach(() => { vi.clearAllMocks(); mock.native=true; mock.invoke.mockImplementation(async (command: string) => command === 'cmd_speech_pack_status' ? { installed: false, downloading: false, downloadedBytes: 0, totalBytes: 147964211, modelName:'Whisper base.en · English' } : undefined); });
it('offers explicit managed English download without starting it when setup opens', async () => {
  const user = userEvent.setup();
  render(<SpeechSetup />);
  const download = await screen.findByRole('button', { name: /Download English pack/ });
  expect(screen.getByText(/142 MiB/)).toBeVisible();
  expect(mock.invoke.mock.calls.every(([command]) => command === 'cmd_speech_pack_status')).toBe(true);
  await user.click(download);
  await waitFor(() => expect(mock.invoke.mock.calls.some(([command]) => command === 'cmd_install_speech_pack')).toBe(true));
});
it('shows failure and permits retry without losing setup', async () => {
  mock.invoke.mockImplementation(async (command: string) => { if (command === 'cmd_speech_pack_status') return {installed:false,downloading:false,downloadedBytes:0,totalBytes:147964211}; if(command==='cmd_install_speech_pack') throw new Error('Download interrupted'); });
  const user = userEvent.setup(); render(<SpeechSetup />);
  await user.click(await screen.findByRole('button', { name: /Download English pack/ }));
  expect(await screen.findByRole('alert')).toHaveTextContent('Download interrupted');
  expect(screen.getByRole('button', { name: /Download English pack/ })).toBeEnabled();
});

it('explains desktop-only speech setup in a browser without a broken retry action', () => {
  mock.native=false;render(<SpeechSetup/>);
  expect(screen.getByText(/Speech setup is available in the desktop app/)).toBeVisible();
  expect(mock.invoke).not.toHaveBeenCalled();
  expect(screen.queryByRole('button',{name:'Retry speech setup'})).not.toBeInTheDocument();
});
