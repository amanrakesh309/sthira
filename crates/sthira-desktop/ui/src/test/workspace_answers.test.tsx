import { useState } from 'react';
import { SearchModal } from '../components/SearchModal';
import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { beforeEach, expect, it, vi } from 'vitest';
import { WorkspaceAnswersPanel } from '../components/WorkspaceAnswersPanel';
const mocks = vi.hoisted(() => ({ ask: vi.fn(), cancel: vi.fn(), catalog: vi.fn() }));
vi.mock('../api/workspaceAnswers', () => ({ askWorkspace: mocks.ask, cancelWorkspaceAnswer: mocks.cancel }));
vi.mock('../api/ipc', () => ({ getProviderCatalog: mocks.catalog, searchAll:vi.fn(async()=>[]) }));
vi.mock('../hooks/useWorkflowSettings', () => ({ useWorkflowSettings: () => ({ settings: { chat: { enabled: true, model_id: 'local' } }, loading: false, error: null }) }));
beforeEach(() => {
  vi.clearAllMocks();
  mocks.cancel.mockResolvedValue(undefined);
  mocks.catalog.mockResolvedValue([{ id: 'ollama', name: 'Local Ollama', is_enabled: true, models: [{ id: 'local', display_name: 'Local QA model', is_enabled: true, is_default: true }] }]);
  mocks.ask.mockResolvedValue({ model_name: 'Local QA model', claims: [{ text: 'Launch is Friday.', source_index: 1, quote: 'The launch is Friday.' }], sources: [{ artifact_id: 'source-id', title: 'Launch note', version: 2, excerpt: 'The launch is Friday.', content_hash: 'hash' }], insufficient_evidence: false });
});
it('asks only on explicit submit and opens the cited exact page', async () => {
  const user = userEvent.setup(), open = vi.fn();
  render(<WorkspaceAnswersPanel onOpenArtifact={open} />);
  await screen.findByRole('option', { name: /Local QA model/ });
  await user.type(screen.getByRole('textbox', { name: 'Question about saved pages' }), 'When is the launch?');
  expect(mocks.ask).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', { name: 'Ask saved pages' }));
  await screen.findByText('Launch is Friday.');
  expect(screen.getByText('The launch is Friday.')).toBeVisible();
  await user.click(screen.getByRole('button', { name: /Launch note.*version 2/ }));
  expect(open).toHaveBeenCalledWith('source-id');
});
it('cancels and ignores a late answer without losing the question', async () => {
  let resolve!: (value: unknown) => void;
  mocks.ask.mockReturnValue(new Promise(r => { resolve = r; }));
  const user = userEvent.setup();
  render(<WorkspaceAnswersPanel onOpenArtifact={vi.fn()} />);
  await screen.findByRole('option', { name: /Local QA model/ });
  await user.type(screen.getByRole('textbox', { name: 'Question about saved pages' }), 'When is the launch?');
  await user.click(screen.getByRole('button', { name: 'Ask saved pages' }));
  await user.click(screen.getByRole('button', { name: 'Stop answering' }));
  resolve({ claims: [{text:'LATE RESULT'}], sources: [] });
  await waitFor(() => expect(mocks.cancel).toHaveBeenCalledOnce());
  expect(screen.queryByText('LATE RESULT')).not.toBeInTheDocument();
  expect(screen.getByRole('textbox')).toHaveValue('When is the launch?');
});
it('explains insufficient saved evidence and keeps the question for retry', async () => {
  mocks.ask.mockResolvedValue({ claims: [], sources: [], insufficient_evidence: true, model_name:'Local QA model' });
  const user = userEvent.setup();
  render(<WorkspaceAnswersPanel onOpenArtifact={vi.fn()} />);
  await screen.findByRole('option', { name: /Local QA model/ });
  await user.type(screen.getByRole('textbox'), 'When is the launch?');
  await user.click(screen.getByRole('button', { name: 'Ask saved pages' }));
  expect(await screen.findByText(/couldn’t find enough saved evidence/i)).toBeVisible();
  expect(screen.getByRole('textbox')).toHaveValue('When is the launch?');
});

it('retains the question through workflow setup and resumes Ask on reopening Search', async () => {
  mocks.catalog.mockResolvedValue([]);
  function Harness(){const [open,setOpen]=useState(true);return <><button onClick={()=>setOpen(true)}>Open Search</button><SearchModal isOpen={open} onClose={()=>setOpen(false)} onOpenProject={vi.fn()} onOpenArtifact={vi.fn()}/></>;}
  const user=userEvent.setup();render(<Harness/>);
  await user.click(screen.getByRole('button',{name:'Ask your workspace'}));
  await user.type(screen.getByRole('textbox',{name:'Question about saved pages'}),'Keep my launch question');
  await user.click(screen.getByRole('button',{name:'Settings → Workflows'}));
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  await user.click(screen.getByRole('button',{name:'Open Search'}));
  expect(await screen.findByRole('textbox',{name:'Question about saved pages'})).toHaveValue('Keep my launch question');
});


it('preserves the question and selected model after a source-change failure and retries explicitly', async () => {
  mocks.ask.mockRejectedValueOnce(new Error('Source evidence changed while answering. Ask again to use the current saved pages.'));
  const user=userEvent.setup();render(<WorkspaceAnswersPanel onOpenArtifact={vi.fn()}/>);
  await screen.findByRole('option',{name:/Local QA model/});
  await user.type(screen.getByRole('textbox',{name:'Question about saved pages'}),'When is the launch?');
  await user.click(screen.getByRole('button',{name:'Ask saved pages'}));
  expect(await screen.findByRole('alert')).toHaveTextContent('Source evidence changed while answering');
  expect(screen.getByRole('textbox',{name:'Question about saved pages'})).toHaveValue('When is the launch?');
  expect(screen.getByRole('combobox',{name:'Answer model'})).toHaveValue('local');
  expect(screen.queryByText('Launch is Friday.')).not.toBeInTheDocument();
  expect(mocks.ask).toHaveBeenCalledTimes(1);
  await user.click(screen.getByRole('button',{name:'Ask saved pages'}));
  expect(await screen.findByText('Launch is Friday.')).toBeVisible();
  expect(mocks.ask).toHaveBeenCalledTimes(2);
});
