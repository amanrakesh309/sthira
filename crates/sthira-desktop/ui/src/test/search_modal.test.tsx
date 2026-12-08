import {findSemantic} from '../api/semanticRetrieval';
import { beforeEach, describe, expect, it, vi } from 'vitest';
import { render, screen, waitFor, fireEvent } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { useState } from 'react';
import { SearchModal } from '../components/SearchModal';
import * as ipc from '../api/ipc';

vi.mock('../api/semanticRetrieval',()=>({findSemantic:vi.fn(),openSearchSettings:vi.fn(),cancelSemanticSearch:vi.fn(async()=>{})}));
vi.mock('../api/ipc', async (original) => ({
  ...await original<typeof ipc>(),
  searchAll: vi.fn(),
}));

describe('SearchModal Global Search (NAV-05)', () => {
  const mockResults = [
    {
      id: 'proj-1',
      kind: 'project' as const,
      title: 'Knowledge Platform',
      excerpt: 'Build local knowledge workspace',
    },
    {
      id: 'art-1',
      kind: 'artifact' as const,
      title: 'Architecture Spec',
      excerpt: 'System components and traits',
    },
  ];

  beforeEach(() => {
    vi.clearAllMocks();
    vi.mocked(ipc.searchAll).mockResolvedValue(mockResults);
  });

  it('renders with dialog semantics and searches vault on input', async () => {
    const user = userEvent.setup();
    const handleClose = vi.fn();
    const handleOpenProject = vi.fn();
    const handleOpenArtifact = vi.fn();

    render(
      <SearchModal
        isOpen={true}
        onClose={handleClose}
        onOpenProject={handleOpenProject}
        onOpenArtifact={handleOpenArtifact}
      />
    );

    const dialog = screen.getByRole('dialog', { name: 'Search workspace' });
    expect(dialog).toBeInTheDocument();
    expect(dialog).toHaveAttribute('aria-modal', 'true');

    const input = screen.getByRole('textbox', { name: 'Search workspace entities' });
    expect(input).toBeInTheDocument();
    expect(input).toHaveFocus();

    await user.type(input, 'Architecture');

    await waitFor(() => {
      expect(ipc.searchAll).toHaveBeenCalledWith('Architecture');
    });

    expect(await screen.findByText('Architecture Spec')).toBeInTheDocument();
    expect(screen.getByText('Knowledge Platform')).toBeInTheDocument();

    // Clicking an artifact result opens it and closes modal
    const item = screen.getByRole('option', { name: 'Open Architecture Spec' });
    await user.click(item);

    expect(handleOpenArtifact).toHaveBeenCalledWith('art-1');
    expect(handleClose).toHaveBeenCalled();
  });

  it('navigates search results with ArrowDown / ArrowUp and selects with Enter', async () => {
    const user = userEvent.setup();
    const handleClose = vi.fn();
    const handleOpenProject = vi.fn();
    const handleOpenArtifact = vi.fn();

    render(
      <SearchModal
        isOpen={true}
        onClose={handleClose}
        onOpenProject={handleOpenProject}
        onOpenArtifact={handleOpenArtifact}
      />
    );

    const input = screen.getByRole('textbox', { name: 'Search workspace entities' });
    await user.type(input, 'test');

    await waitFor(() => {
      expect(screen.getByText('Knowledge Platform')).toBeInTheDocument();
    });

    const options = screen.getAllByRole('option');
    expect(options).toHaveLength(2);
    // Initially first item is selected (index 0)
    expect(options[0]).toHaveAttribute('aria-selected', 'true');
    expect(options[1]).toHaveAttribute('aria-selected', 'false');

    // Press ArrowDown -> moves to index 1
    fireEvent.keyDown(input, { key: 'ArrowDown' });
    expect(options[0]).toHaveAttribute('aria-selected', 'false');
    expect(options[1]).toHaveAttribute('aria-selected', 'true');

    // Press Enter on second option ('Architecture Spec')
    fireEvent.keyDown(input, { key: 'Enter' });
    expect(handleOpenArtifact).toHaveBeenCalledWith('art-1');
    expect(handleClose).toHaveBeenCalled();
  });

  it('restores focus to the opener element when dismissed via Escape', async () => {
    const user = userEvent.setup();

    function TestApp() {
      const [isOpen, setIsOpen] = useState(false);
      return (
        <div>
          <button
            type="button"
            data-testid="search-opener-btn"
            onClick={() => setIsOpen(true)}
          >
            Open Search
          </button>
          <SearchModal
            isOpen={isOpen}
            onClose={() => setIsOpen(false)}
            onOpenProject={vi.fn()}
            onOpenArtifact={vi.fn()}
          />
        </div>
      );
    }

    render(<TestApp />);

    const opener = screen.getByTestId('search-opener-btn');
    opener.focus();
    expect(opener).toHaveFocus();

    // Click opener button
    await user.click(opener);

    // Modal is open, input is focused
    const input = await screen.findByRole('textbox', { name: 'Search workspace entities' });
    expect(input).toHaveFocus();

    // Press Escape
    fireEvent.keyDown(input, { key: 'Escape' });

    // Modal closes and focus is restored to opener
    await waitFor(() => {
      expect(opener).toHaveFocus();
    });
  });

  it('shows truthful empty state guidance when search yields no matches', async () => {
    vi.mocked(ipc.searchAll).mockResolvedValue([]);
    const user = userEvent.setup();

    render(
      <SearchModal
        isOpen={true}
        onClose={vi.fn()}
        onOpenProject={vi.fn()}
        onOpenArtifact={vi.fn()}
      />
    );

    const input = screen.getByRole('textbox', { name: 'Search workspace entities' });
    await user.type(input, 'NonExistent');

    await waitFor(() => {
      expect(screen.getByText(/No matching projects or pages found for/)).toBeInTheDocument();
    });
  });

  it('traps Tab inside the search dialog and activates focused options with Space or Enter (F-B5-018)', async () => {
    const user = userEvent.setup();
    const handleClose = vi.fn();
    const handleOpenProject = vi.fn();
    const handleOpenArtifact = vi.fn();

    render(
      <div>
        <button type="button" data-testid="outside-before">Before</button>
        <SearchModal
          isOpen={true}
          onClose={handleClose}
          onOpenProject={handleOpenProject}
          onOpenArtifact={handleOpenArtifact}
        />
        <button type="button" data-testid="outside-after">After</button>
      </div>
    );

    const dialog = screen.getByTestId('search-workspace-dialog');
    const input = screen.getByRole('textbox', { name: 'Search workspace entities' });
    await user.type(input, 'Platform');

    await waitFor(() => {
      expect(screen.getByRole('option', { name: 'Open Knowledge Platform' })).toBeInTheDocument();
    });

    const closeBtn = screen.getByRole('button', { name: 'Close search' });
    const clearBtn = screen.getByRole('button', { name: 'Clear search input' });
    const firstOption = screen.getByRole('option', { name: 'Open Knowledge Platform' });
    const secondOption = screen.getByRole('option', { name: 'Open Architecture Spec' });

    // Mode choices precede the input; wrapping still stays inside the dialog.
    input.focus();
    await user.tab({ shift: true });
    expect(screen.getByRole('button', { name: 'Ask your workspace' })).toHaveFocus();
    await user.tab({ shift: true });
    expect(screen.getByRole('button', { name: 'Find pages & projects' })).toHaveFocus();
    await user.tab({ shift: true });
    expect(secondOption).toHaveFocus();
    expect(dialog.contains(document.activeElement)).toBe(true);

    // Tab forward from the last option wraps through both mode choices.
    await user.tab();
    expect(screen.getByRole('button', { name: 'Find pages & projects' })).toHaveFocus();
    await user.tab();
    expect(screen.getByRole('button', { name: 'Ask your workspace' })).toHaveFocus();
    await user.tab();
    expect(input).toHaveFocus();

    // Tab sequentially across clear -> Esc -> firstOption -> secondOption -> wraps
    await user.tab();
    expect(clearBtn).toHaveFocus();
    await user.tab();
    expect(closeBtn).toHaveFocus();
    await user.tab();
    expect(firstOption).toHaveFocus();

    // Pressing Space on a focused div[role="option"] opens the project and closes SearchModal
    fireEvent.keyDown(firstOption, { key: ' ' });
    expect(handleOpenProject).toHaveBeenCalledWith('proj-1');
    expect(handleClose).toHaveBeenCalledTimes(1);

    // Pressing Enter directly on second option also opens artifact
    fireEvent.keyDown(secondOption, { key: 'Enter' });
    expect(handleOpenArtifact).toHaveBeenCalledWith('art-1');
  });
});

it('reports a failed search separately from no matches and retries the same query', async () => {
  const user = userEvent.setup();
  vi.mocked(ipc.searchAll).mockRejectedValueOnce(new Error('Database busy')).mockResolvedValueOnce([
    {id: 'recovered', kind: 'artifact', title: 'Recovered page', excerpt: ''},
  ]);
  render(<SearchModal isOpen onClose={vi.fn()} onOpenProject={vi.fn()} onOpenArtifact={vi.fn()} />);
  await user.type(screen.getByRole('textbox', {name: 'Search workspace entities'}), 'architecture');
  expect(await screen.findByRole('alert')).toHaveTextContent('Couldn’t search your workspace.');
  expect(screen.queryByText(/No matching projects or pages/)).not.toBeInTheDocument();
  await user.click(screen.getByRole('button', {name: 'Retry search'}));
  expect(await screen.findByRole('option', {name: 'Open Recovered page'})).toBeInTheDocument();
  expect(ipc.searchAll).toHaveBeenLastCalledWith('architecture');
  expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  expect(screen.getByRole('textbox', {name: 'Search workspace entities'})).toHaveFocus();
});

it('keeps ordinary Find model-free and exposes meaning matching only for permitted development personal search',async()=>{
 vi.stubEnv('VITE_DEV_SEMANTIC_RETRIEVAL','1');vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','');vi.mocked(ipc.searchAll).mockResolvedValue([]);vi.mocked(findSemantic).mockResolvedValue({hits:[{artifact_id:'harbor',title:'Port notes',version:1,content_hash:'qa',excerpt:'The harbor is quiet.'}],semantic_used:false,notice:'Keyword matches. Embedding service unavailable.'});
 const user=userEvent.setup();const view=render(<SearchModal isOpen onClose={()=>{}} onOpenArtifact={()=>{}} onOpenProject={()=>{}}/>);
 await user.type(screen.getByRole('textbox',{name:'Search workspace entities'}),'harbor');await waitFor(()=>expect(ipc.searchAll).toHaveBeenCalledWith('harbor'));expect(findSemantic).not.toHaveBeenCalled();
 await user.click(screen.getByRole('checkbox',{name:/Include meaning/}));expect(await screen.findByText('Port notes')).toBeInTheDocument();expect(screen.getByRole('status')).toHaveTextContent('Embedding service unavailable');
 view.rerender(<SearchModal isOpen allowWorkspaceAnswers={false} onClose={()=>{}} onOpenArtifact={()=>{}} onOpenProject={()=>{}}/>);expect(screen.queryByRole('checkbox',{name:/Include meaning/})).not.toBeInTheDocument();
 vi.unstubAllEnvs();
});


it('shows the focused semantic preview and opens the original page by identity',async()=>{
 vi.stubEnv('VITE_DEV_SEMANTIC_RETRIEVAL','1');vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','');
 vi.mocked(ipc.searchAll).mockResolvedValue([]);
 vi.mocked(findSemantic).mockResolvedValue({hits:[{artifact_id:'durability',title:'Journal notes',version:7,content_hash:'saved-hash',excerpt:'An opening block that hides the useful sentence.',...{preview:'The checkpoint checksum must be verified before reopening.'}}],semantic_used:true,notice:'Current saved pages.'});
 const open=vi.fn();const user=userEvent.setup();render(<SearchModal isOpen onClose={()=>{}} onOpenArtifact={open} onOpenProject={()=>{}}/>);
 await user.type(screen.getByRole('textbox',{name:'Search workspace entities'}),'checkpoint checksum');
 await user.click(screen.getByRole('checkbox',{name:/Include meaning/}));
 expect(await screen.findByText('The checkpoint checksum must be verified before reopening.')).toBeVisible();
 expect(screen.queryByText('An opening block that hides the useful sentence.')).not.toBeInTheDocument();
 await user.click(screen.getByRole('option',{name:'Open Journal notes'}));expect(open).toHaveBeenCalledWith('durability');vi.unstubAllEnvs();
});
