import { useState } from 'react';
import { act, render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { HomeView as ActualHomeView } from '../components/HomeView';
import { HomeLayoutSettings } from '../components/HomeLayoutSettings';

function HomeView(props: React.ComponentProps<typeof ActualHomeView>) {
 const [open, setOpen] = useState(false);
 return <><ActualHomeView {...props}/><button type="button" onClick={() => setOpen(true)}>Home layout settings</button>{open && <HomeLayoutSettings registerBeforeLeave={props.registerBeforeLeave}/>}</>;
}
import { moveBlockVertical, stackRow, addBlockToRows } from '../components/HomeCustomizer';
import {
  defaultHomeLayout,
  type HomeBlockView,
  type HomeLayout,
  type HomeLayoutView,
} from '../api/homeLayout';

const mocks = vi.hoisted(() => ({ get: vi.fn(), save: vi.fn(), search: vi.fn(), types: vi.fn(), counts: vi.fn() }));
vi.mock('../api/homeLayout', async (original) => ({
  ...await original<typeof import('../api/homeLayout')>(),
  getHomeLayout: mocks.get,
  saveHomeLayout: mocks.save,
}));
vi.mock('../api/connections', () => ({ searchConnectionTargets: mocks.search }));
vi.mock('../api/ipc', () => ({
  getProviderCatalog: vi.fn().mockResolvedValue([]),
  createPage: vi.fn(),
  saveArtifact: vi.fn(),
  executePlanAction: vi.fn(),
  streamAdaptiveRun: vi.fn(),
  listObjectTypes: mocks.types,
  getObjectTypeCounts: mocks.counts,
}));

let stored: HomeLayoutView;
const props = () => ({
  homeState: { projects: [], recent_items: [], loose_captures: [] },
  onOpenProject: vi.fn(),
  onOpenArtifact: vi.fn(),
  onOpenCanvas: vi.fn(),
  onOpenFlow: vi.fn(),
  onRefresh: vi.fn(),
  onNavigateWorkspaceIndex: vi.fn(),
  onOpenObjectCollection: vi.fn(),
});

function resolveBlocks(layout: HomeLayout): HomeBlockView[] {
  const out: HomeBlockView[] = [];
  for (const row of layout.rows) {
    for (const block of row.blocks) {
      if (block.kind === 'item') {
        const isObj = block.target.kind === 'artifact' && block.target.id.startsWith('obj-');
        out.push({
          id: block.id,
          kind: 'item',
          available: block.target.kind !== 'artifact' || block.target.id !== 'gone',
          title:
            block.target.kind === 'artifact' && block.target.id === 'gone'
              ? null
              : block.target.kind === 'project'
                ? 'Exact saved project'
                : isObj
                  ? 'Exact custom object'
                  : 'Exact saved page',
          type_label: block.target.kind === 'project' ? 'Project' : isObj ? 'Book' : 'Page',
          meta: isObj ? 'Reading · Parent project' : 'Parent project',
          project_id: block.target.kind === 'artifact' ? 'parent-project' : null,
          is_object: isObj,
          object_icon: isObj ? '📚' : null,
        });
      } else if (block.kind === 'object_list') {
        out.push({
          id: block.id,
          kind: 'object_list',
          available: true,
          type_name: block.type_id === 'book' ? 'Book' : 'Idea',
          object_icon: block.type_id === 'book' ? '📚' : '💡',
          total_count: 2,
          items: [
            {
              artifact_id: `${block.type_id}-1`,
              title: 'First tracked item',
              project_id: 'parent-project',
              meta: 'In progress',
              updated_at: 2000,
            },
            {
              artifact_id: `${block.type_id}-2`,
              title: 'Second tracked item',
              project_id: null,
              meta: null,
              updated_at: 1000,
            },
          ].slice(0, block.limit),
        });
      }
    }
  }
  return out;
}

beforeEach(() => {
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '');
  vi.clearAllMocks();
  stored = { vault_id: 'test-vault', state: { revision: 0, layout: defaultHomeLayout() }, blocks: [] };
  mocks.get.mockImplementation(async () => structuredClone(stored));
  mocks.types.mockResolvedValue([
    { id: 'idea', display_name: 'Idea', icon: '💡', color: '#49583D', schema: [], is_system: true, created_at: 1000 },
    { id: 'book', display_name: 'Book', icon: '📚', color: '#BE8B41', schema: [], is_system: false, created_at: 1000 },
  ]);
  mocks.counts.mockResolvedValue({ idea: 2, book: 1 });
  mocks.search.mockResolvedValue([]);
  mocks.save.mockImplementation(async (vault: string, revision: number, layout: HomeLayout) => {
    if (vault !== stored.vault_id || revision !== stored.state.revision) {
      throw new Error('Home changed in another window. Your edits were kept.');
    }
    stored = {
      vault_id: vault,
      state: { revision: revision + 1, layout: structuredClone(layout) },
      blocks: resolveBlocks(layout),
    };
    return structuredClone(stored);
  });
});
afterEach(() => vi.unstubAllEnvs());

async function enterCustomization() {
  const button = screen.getByRole('button', { name: 'Home layout settings' });
  await waitFor(() => expect(button).toBeEnabled());
  await userEvent.setup().click(button);
  return screen.getByRole('region', { name: 'Home customization controls' });
}

it('keeps the existing Home as the unsaved default without artwork tiles', async () => {
  render(<HomeView {...props()} />);
  await waitFor(() => expect(mocks.get).toHaveBeenCalled());
  expect(screen.getByRole('heading', { name: 'Make room to think.' })).toBeInTheDocument();
  expect(screen.getByRole('heading', { name: 'Your projects' })).toBeInTheDocument();
  expect(screen.getByRole('heading', { name: 'Pick up where you left off' })).toBeInTheDocument();
  expect(document.querySelectorAll('.home-row')).toHaveLength(3);
  expect(document.querySelector('.home-featured-art')).not.toBeInTheDocument();
  expect(mocks.save).not.toHaveBeenCalled();
});

it('builds two-column rows with object-type lists, saved items, stack/combine, horizontal/vertical moves, and capture draft preservation', async () => {
  const user = userEvent.setup();
  const handlers = props();
  render(<HomeView {...handlers} />);

  await user.type(screen.getByLabelText('Your thought or question'), 'Unfinished draft thought');
  const bar = await enterCustomization();

  await user.clear(screen.getByLabelText('Home title'));
  await user.type(screen.getByLabelText('Home title'), 'Personal workspace');

  // Add an Object-type list (Book) as its own row, then combine Your projects + Book side by side!
  await user.click(within(bar).getByRole('button', { name: 'Add section' }));
  let picker = await screen.findByRole('dialog', { name: 'Add to Home' });
  await user.click(within(picker).getByRole('button', { name: /Book/ }));
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

  // Move the newly added Book row (row 4) up next to Projects (above Recent).
  await user.click(screen.getByRole('button', { name: 'Move row 4 up' }));
  // Combine row 2 (Your projects) with row 3 (Book list) into Two columns.
  const row2Controls = screen.getByRole('region', { name: 'Row 2 arrangement' });
  await user.click(within(row2Controls).getByRole('button', { name: 'Two columns' }));

  const row2 = document.querySelectorAll('.home-layout-settings-row')[1]!;
  expect(row2.getAttribute('data-columns')).toBe('2');

  // Move Book left within row 2, then back right cleanly.
  await user.click(screen.getByRole('button', { name: 'Move Book left' }));
  expect(
    Array.from(row2.querySelectorAll('.home-layout-block')).map((n) => n.getAttribute('data-block-kind')),
  ).toEqual(['object_list', 'projects']);
  await user.click(screen.getByRole('button', { name: 'Move Book right' }));
  expect(
    Array.from(row2.querySelectorAll('.home-layout-block')).map((n) => n.getAttribute('data-block-kind')),
  ).toEqual(['projects', 'object_list']);

  // Also add an individual saved object beside Recent OR as a compact saved item row.
  mocks.search.mockResolvedValue([
    { kind: 'artifact', id: 'obj-book-1', title: 'Reading Log Entry', type_label: 'Book', project_id: 'parent-project' },
  ]);
  await user.click(within(bar).getByRole('button', { name: 'Add section' }));
  picker = await screen.findByRole('dialog', { name: 'Add to Home' });
  await user.type(within(picker).getByLabelText('Find a saved page, project or object'), 'Reading');
  await user.click(await within(picker).findByRole('button', { name: /Reading Log Entry/ }));
  await waitFor(() => expect(screen.queryByRole('dialog')).not.toBeInTheDocument());

  await user.click(within(bar).getByRole('button', { name: 'Save Home' }));
  await waitFor(() =>
    expect(screen.getByRole('status')).toHaveTextContent('Home layout saved.'),
  );

  // Capture draft survived row/column changes cleanly!
  expect(screen.getByLabelText('Your thought or question')).toHaveValue('Unfinished draft thought');

  // Object-type list renders real items and View all opens exact collection.
  expect(screen.getByRole('button', { name: /First tracked item/ })).toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: /First tracked item/ }));
  expect(handlers.onOpenArtifact).toHaveBeenCalledWith('book-1', 'parent-project');

  const bookCard = document.querySelector('.home-object-list-card')!;
  await user.click(within(bookCard as HTMLElement).getByRole('button', { name: /View all/ }));
  expect(handlers.onOpenObjectCollection).toHaveBeenCalledWith('book');

  // Saved individual object opens exact artifact.
  await user.click(screen.getByRole('button', { name: /Exact custom object/ }));
  expect(handlers.onOpenArtifact).toHaveBeenCalledWith('obj-book-1', 'parent-project');
});

it('stacks a two-column row cleanly and removes blocks without deleting data', async () => {
  const user = userEvent.setup();
  stored.state.layout.rows = [
    { id: 'r1', blocks: [{ kind: 'capture', id: 'cap' }] },
    {
      id: 'r2',
      blocks: [
        { kind: 'projects', id: 'proj' },
        { kind: 'object_list', id: 'ideas', type_id: 'idea', label: 'Quick Ideas', limit: 5 },
      ],
    },
  ];
  stored.blocks = resolveBlocks(stored.state.layout);
  render(<HomeView {...props()} />);
  await enterCustomization();

  const row2 = screen.getByRole('region', { name: 'Row 2 arrangement' });
  await user.click(within(row2).getByRole('button', { name: 'Stack' }));
  expect(document.querySelectorAll('.home-layout-settings-row')).toHaveLength(3);

  await user.click(screen.getByRole('button', { name: /Remove Quick Ideas from Home/ }));
  expect(within(screen.getByRole('region', {name:'Home layout settings'})).queryByText('Quick Ideas')).not.toBeInTheDocument();
  await user.click(screen.getByRole('button', { name: 'Save Home' }));
  await waitFor(() => expect(mocks.save).toHaveBeenCalled());
  expect(stored.state.layout.rows).toHaveLength(2);
});

it('cancels edits and makes Reset layout a reviewable draft until Save', async () => {
  stored.state.layout.title = 'Existing personal Home';
  render(<HomeView {...props()} />);
  const user = userEvent.setup();
  let bar = await enterCustomization();
  await user.click(within(bar).getByRole('button', { name: 'Reset layout' }));
  expect(screen.getByLabelText('Home title')).toHaveValue('Make room to think.');
  await user.click(within(bar).getByRole('button', { name: 'Cancel' }));
  await waitFor(() => expect(screen.getByRole('heading', { name: 'Existing personal Home' })).toBeVisible());
  expect(mocks.save).not.toHaveBeenCalled();

  bar = await enterCustomization();
  await user.click(within(bar).getByRole('button', { name: 'Reset layout' }));
  await user.click(within(bar).getByRole('button', { name: 'Save Home' }));
  await waitFor(() => expect(screen.getByRole('heading', { name: 'Make room to think.' })).toBeVisible());
});

it('retains failed saves, blocks navigation, resolves conflicts via reload, and preserves vault reset isolation', async () => {
  let guard: (() => Promise<boolean>) | null = null;
  const user = userEvent.setup();
  render(<HomeView {...props()} registerBeforeLeave={(value) => { guard = value; }} />);
  let bar = await enterCustomization();

  await user.clear(screen.getByLabelText('Home title'));
  await user.type(screen.getByLabelText('Home title'), 'Still in progress');
  await act(async () => expect(await guard!()).toBe(false));

  const implementation = mocks.save.getMockImplementation()!;
  mocks.save.mockRejectedValueOnce(new Error('Synthetic storage failure'));
  await user.click(within(bar).getByRole('button', { name: 'Save Home' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('Synthetic storage failure');
  expect(screen.getByLabelText('Home title')).toHaveValue('Still in progress');
  expect(stored.state.revision).toBe(0);

  // Conflict handling
  mocks.save.mockImplementation(implementation);
  stored.state.revision = 1;
  stored.state.layout.title = 'Other window title';
  await user.click(within(bar).getByRole('button', { name: 'Save Home' }));
  expect(await screen.findByRole('alert')).toHaveTextContent('another window');
  expect(screen.getByLabelText('Home title')).toHaveValue('Still in progress');

  // Failed reload preserves draft and reports error cleanly
  mocks.get.mockRejectedValueOnce(new Error('Saved Home could not be read'));
  await user.click(within(bar).getByRole('button', { name: 'Discard edits and reload saved Home' }));
  await waitFor(() => expect(within(bar).getByRole('alert')).toHaveTextContent('Saved Home could not be read'));
  expect(screen.getByLabelText('Home title')).toHaveValue('Still in progress');
  expect(within(bar).getByRole('button', { name: 'Save Home' })).toBeDisabled();

  // Succeeding reload restores other window state
  await user.click(within(bar).getByRole('button', { name: 'Discard edits and reload saved Home' }));
  await waitFor(() => expect(screen.getByLabelText('Home title')).toHaveValue('Other window title'));
  expect(within(bar).getByRole('button', { name: 'Save Home' })).toBeEnabled();

  // Late save result after vault reset is discarded cleanly
  let finish: (value: HomeLayoutView) => void = () => {};
  mocks.save.mockImplementation(() => new Promise((resolve) => { finish = resolve; }));
  await user.click(within(bar).getByRole('button', { name: 'Save Home' }));
  stored = { vault_id: 'new-vault', state: { revision: 0, layout: defaultHomeLayout() }, blocks: [] };
  act(() => window.dispatchEvent(new Event('sthira:vault-reset')));
  await act(async () =>
    finish({
      vault_id: 'test-vault',
      state: { revision: 2, layout: { ...defaultHomeLayout(), title: 'Stale vault result' } },
      blocks: [],
    }),
  );
  await waitFor(() => expect(screen.getByRole('heading', { name: 'Make room to think.' })).toBeVisible());
  expect(screen.queryByText('Stale vault result')).not.toBeInTheDocument();
});

it('keeps unavailable and beta-deferred object blocks disabled without hiding custom layout', async () => {
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '1');
  stored.state.layout.rows.push({
    id: 'extra',
    blocks: [
      { kind: 'item', id: 'gone-item', target: { kind: 'artifact', id: 'gone' }, label: 'Deleted note' },
      { kind: 'object_list', id: 'ideas-list', type_id: 'idea', label: 'Ideas', limit: 5 },
    ],
  });
  stored.blocks = resolveBlocks(stored.state.layout);
  render(<HomeView {...props()} />);
  expect(await screen.findByRole('button', { name: /Deleted note/ })).toBeDisabled();
  expect(screen.getByText('This item is no longer available')).toBeVisible();
  expect(screen.getByText('Object collections are deferred in the public beta.')).toBeVisible();

  const bar = await enterCustomization();
  await userEvent.setup().click(within(bar).getByRole('button', { name: 'Add section' }));
  const picker = await screen.findByRole('dialog', { name: 'Add to Home' });
  expect(within(picker).queryByText('Object-type list')).not.toBeInTheDocument();
  expect(mocks.types).not.toHaveBeenCalled();
});

it('locks the entire layout draft while a save is pending', async () => {
  let finish!: (value: HomeLayoutView) => void;
  mocks.save.mockImplementation(() => new Promise(resolve => { finish = resolve; }));
  const user = userEvent.setup(); render(<HomeView {...props()} />);
  const bar = await enterCustomization();
  await user.type(screen.getByLabelText('Home title'), ' saved');
  await user.click(within(bar).getByRole('button', {name: 'Save Home'}));
  expect(screen.getByLabelText('Home title')).toBeDisabled();
  expect(screen.getByLabelText('Home description')).toBeDisabled();
  expect(screen.getByRole('button', {name: 'Move row 1 down'})).toBeDisabled();
  expect(screen.getByRole('button', {name: /Remove Capture from Home/})).toBeDisabled();
  await act(async () => finish(structuredClone(stored)));
});
it('clears the mounted capture text and mode when the vault is reset', async () => {
  const user = userEvent.setup(); render(<HomeView {...props()} />);
  await waitFor(() => expect(screen.getByRole('button', {name: 'Home layout settings'})).toBeEnabled());
  await user.type(screen.getByLabelText('Your thought or question'), 'Words from old vault');
  stored = {vault_id:'fresh-vault',state:{revision:0,layout:defaultHomeLayout()},blocks:[]};
  act(() => window.dispatchEvent(new Event('sthira:vault-reset')));
  await waitFor(() => expect(mocks.get).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(screen.getByLabelText('Your thought or question')).toHaveValue(''));
});
it('keeps every layout movement within the supported row limit', () => {
  const rows = Array.from({length:16}, (_,i) => ({id:`row-${i}`, blocks:[
    {kind:'item' as const,id:`item-${i}-a`,target:{kind:'pages' as const},label:''},
    ...(i<2?[{kind:'item' as const,id:`item-${i}-b`,target:{kind:'pages' as const},label:''}]:[])
  ]}));
  expect(moveBlockVertical(rows,0,0,1)).toBe(rows);
  expect(stackRow(rows,0)).toBe(rows);
  expect(addBlockToRows(rows,{kind:'item',id:'extra',target:{kind:'pages'},label:''},null)).toBe(rows);
});

it('retains hidden migrated blocks and lets the user reveal them without re-adding sources', async () => {
  stored.state.layout.rows.push({id:'hidden-row',hidden:true,blocks:[{kind:'item',id:'hidden-item',target:{kind:'artifact',id:'kept'},label:'Saved for later'}]});
  stored.blocks = resolveBlocks(stored.state.layout);
  const user=userEvent.setup();render(<HomeView {...props()}/>);
  await waitFor(()=>expect(screen.getByRole('button',{name:'Home layout settings'})).toBeEnabled());
  expect(screen.queryByRole('button',{name:/Saved for later/})).not.toBeInTheDocument();
  const bar=await enterCustomization();
  await user.click(screen.getByRole('checkbox',{name:'Show row 4 on Home'}));
  await user.click(within(bar).getByRole('button',{name:'Save Home'}));
  expect(await screen.findByRole('button',{name:/^Saved for later/})).toBeVisible();
  expect(stored.state.layout.rows[3].blocks[0].id).toBe('hidden-item');
});

it('retains the unsent capture across hiding, reparenting and removing/re-adding its block', async () => {
  const user=userEvent.setup();render(<HomeView {...props()}/>);
  await waitFor(()=>expect(screen.getByRole('button',{name:'Home layout settings'})).toBeEnabled());
  await user.type(screen.getByLabelText('Your thought or question'),'My unsent words');
  let bar=await enterCustomization();
  await user.click(screen.getByRole('checkbox',{name:'Show row 1 on Home'}));
  await user.click(within(bar).getByRole('button',{name:'Save Home'}));
  expect(screen.queryByLabelText('Your thought or question')).not.toBeInTheDocument();
  bar=await enterCustomization();await user.click(screen.getByRole('checkbox',{name:'Show row 1 on Home'}));
  await user.click(within(bar).getByRole('button',{name:'Save Home'}));
  await waitFor(() => expect(screen.getByLabelText('Your thought or question')).toHaveValue('My unsent words'));
  await user.click(screen.getByRole('button',{name:'Move Capture down'}));
  expect(screen.getByLabelText('Your thought or question')).toHaveValue('My unsent words');
  await user.click(screen.getByRole('button',{name:/Remove Capture from Home/}));
  await user.click(within(bar).getByRole('button',{name:'Add section'}));
  const picker=await screen.findByRole('dialog',{name:'Add to Home'});
  await user.click(within(picker).getByRole('button',{name:/Capture and ask/}));
  expect(screen.getByLabelText('Your thought or question')).toHaveValue('My unsent words');
});

it('can add an empty custom type whose ID matches a JavaScript prototype key', async () => {
  mocks.types.mockResolvedValue([{id:'constructor',display_name:'Constructor',icon:'📦',schema:[],is_system:false,created_at:1}]);
  mocks.counts.mockResolvedValue({});
  render(<HomeView {...props()}/>);const bar=await enterCustomization();
  await userEvent.setup().click(within(bar).getByRole('button',{name:'Add section'}));
  const picker=await screen.findByRole('dialog',{name:'Add to Home'});
  const type=await within(picker).findByRole('button',{name:/Constructor/});
  expect(type).toHaveTextContent('0 saved');
  await userEvent.setup().click(type);
  expect(document.querySelector('[data-block-kind="object_list"]')).toBeInTheDocument();
});
