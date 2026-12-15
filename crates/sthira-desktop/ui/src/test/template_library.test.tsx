import { useRef, useState } from 'react';
import { render, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';

vi.mock('../api/ipc', async (importOriginal) => {
  const original = await importOriginal<typeof import('../api/ipc')>();
  return { ...original, isTauri: false };
});

import { TemplateLibraryManager } from '../components/TemplateLibraryManager';
import { ModelSettingsModal } from '../components/ModelSettingsModal';
import { CaptureTemplateDialog } from '../components/CaptureTemplateDialog';
import {
  createSynthesisTemplate, deleteSynthesisTemplate, listSynthesisTemplates,
  updateSynthesisTemplate, renderTemplateSkeleton,
} from '../api/synthesisTemplates';

beforeEach(() => localStorage.clear());
afterEach(() => { vi.unstubAllEnvs(); vi.restoreAllMocks(); });

describe('template library (browser fixture)', () => {
  it('lists built-ins, filters by workflow, and previews rendered structure', async () => {
    const user = userEvent.setup();
    render(<TemplateLibraryManager />);
    expect(await screen.findByText('Research: Deep Dive')).toBeInTheDocument();
    expect(screen.getByText('Plan: MVP / Product Roadmap')).toBeInTheDocument();
    await user.click(screen.getByTestId('template-filter-plan'));
    expect(screen.queryByText('Research: Deep Dive')).not.toBeInTheDocument();
    expect(screen.getByText('Plan: MVP / Product Roadmap')).toBeInTheDocument();
    await user.click(screen.getByTestId('template-preview-plan-mvp-roadmap'));
    const preview = await screen.findByTestId('template-preview-body');
    expect(preview.textContent).toContain('Example page title');
    expect(preview.textContent).toContain('MVP scope');
    expect(screen.getByTestId('template-preview')).toHaveFocus();
    await user.click(screen.getByRole('button', { name: 'Close preview' }));
    expect(screen.queryByTestId('template-preview')).not.toBeInTheDocument();
    expect(screen.getByTestId('template-preview-plan-mvp-roadmap')).toHaveFocus();
  });

  it('creates, edits, duplicates, defaults, archives, and deletes a custom template', async () => {
    const user = userEvent.setup();
    render(<TemplateLibraryManager />);
    await screen.findByText('Research: Deep Dive');
    await user.click(screen.getByTestId('template-new'));
    await user.type(screen.getByTestId('template-name'), 'Roots and Reason');
    expect((screen.getByTestId('template-name') as HTMLInputElement).value).toBe('Roots and Reason');
    await user.clear(screen.getByTestId('template-skeleton'));
    await user.click(screen.getByTestId('template-skeleton'));
    await user.paste('# {{title}}\n\n## Scope\n\n## Sources');
    await user.selectOptions(screen.getByTestId('template-target-mode'), 'research');
    await waitFor(() => expect(screen.getByTestId('template-save')).toBeEnabled());
    await user.click(screen.getByTestId('template-save'));
    const created = (await listSynthesisTemplates('research')).find(t => t.name === 'Roots and Reason')!;
    expect(await screen.findByTestId(`template-list-item-${created.id}`)).toHaveTextContent('Roots and Reason');
    expect(created.is_builtin).toBe(false);
    expect(created.version).toBe(1);

    await user.click(screen.getByTestId(`template-actions-${created.id}`));
    await user.click(screen.getByTestId(`template-edit-${created.id}`));
    const name = screen.getByTestId('template-name');
    await user.clear(name);
    await user.type(name, 'Roots and Reason v2');
    await user.click(screen.getByTestId('template-save'));
    const edited = (await listSynthesisTemplates('research')).find(t => t.id === created.id)!;
    expect(edited.name).toBe('Roots and Reason v2');
    expect(edited.version).toBe(2);

    await user.click(screen.getByTestId(`template-actions-${created.id}`));
    await user.click(screen.getByTestId(`template-default-${created.id}`));
    await waitFor(async () => {
      const rows = await listSynthesisTemplates('research');
      expect(rows.filter(t => t.is_default)).toHaveLength(1);
    });

    await user.click(screen.getByTestId(`template-actions-${created.id}`));
    await user.click(screen.getByTestId(`template-duplicate-${created.id}`));
    const copy = (await listSynthesisTemplates('research')).find(t => t.name === 'Roots and Reason v2 (copy)')!;
    expect(await screen.findByTestId(`template-list-item-${copy.id}`)).toHaveTextContent('Roots and Reason v2 (copy)');

    vi.spyOn(window, 'confirm').mockReturnValue(true);
    await user.click(screen.getByTestId(`template-actions-${created.id}`));
    await user.click(screen.getByTestId(`template-archive-${created.id}`));
    await waitFor(async () => {
      const rows = await listSynthesisTemplates('research');
      expect(rows.some(t => t.id === created.id)).toBe(false);
    });
    await user.click(screen.getByLabelText(/Show archived/i));
    expect(await screen.findByText('Archived')).toBeInTheDocument();
    await user.click(screen.getByTestId(`template-actions-${created.id}`));
    await user.click(screen.getByTestId(`template-delete-${created.id}`));
    await waitFor(async () => {
      const rows = await listSynthesisTemplates('research', { includeArchived: true });
      expect(rows.some(t => t.id === created.id)).toBe(false);
    });
  });

  it('shows a semantic table with saved dates and no invented date for unknown timestamps', async () => {
    const created = await createSynthesisTemplate({ name: 'Saved structure', target_mode: 'plan', description: 'A custom project plan.', template_skeleton_md: '# {{title}}', guidance: '' });
    render(<TemplateLibraryManager />);
    const row = await screen.findByTestId(`template-list-item-${created.id}`);
    const table = screen.getByRole('table', { name: 'Templates' });
    expect(within(table).getAllByRole('columnheader').map(header => header.textContent)).toEqual(['Template', 'Workflow', 'Type', 'Status', 'Updated', 'Actions']);
    expect(within(row).getByRole('rowheader')).toHaveTextContent('Saved structure');
    expect(within(row).getByText('Custom')).toBeInTheDocument();
    expect(within(row).getByText('Active')).toBeInTheDocument();
    expect(row.querySelector('time')).toHaveAttribute('datetime', new Date(created.updated_at).toISOString());
    const builtin = screen.getByTestId('template-list-item-research-deep-dive');
    expect(builtin.querySelector('time')).toBeNull();
    expect(within(builtin).getByLabelText('Update date unavailable')).toHaveTextContent('—');
    expect(screen.queryByTestId('template-preview')).not.toBeInTheDocument();
  });

  it('closes a row action menu with Escape while keeping Settings open and restoring focus', async () => {
    vi.stubEnv('VITE_STHIRA_PUBLIC_BETA', '');
    const user = userEvent.setup(), close = vi.fn();
    render(<ModelSettingsModal isOpen initialTab="templates" onClose={close} onVaultMutated={vi.fn()} />);
    const trigger = await screen.findByRole('button', { name: 'Actions for Research: Deep Dive' });
    trigger.focus();
    await user.keyboard('{ArrowDown}');
    expect(await screen.findByRole('menu')).toBeInTheDocument();
    expect(screen.getByRole('menuitem', { name: 'Duplicate' })).toHaveFocus();
    await user.keyboard('{Escape}');
    expect(screen.queryByRole('menu')).not.toBeInTheDocument();
    expect(trigger).toHaveFocus();
    expect(close).not.toHaveBeenCalled();
    await user.keyboard('{Escape}');
    expect(close).toHaveBeenCalledOnce();
  });

  it('rejects stale edits, blank names, and oversized skeletons in the domain layer', async () => {
    const created = await createSynthesisTemplate({ name: 'Versioned', target_mode: 'plan', description: '', template_skeleton_md: '# {{title}}', guidance: '', expected_version: null });
    const first = await updateSynthesisTemplate({ id: created.id, name: 'Versioned', target_mode: 'plan', description: '', template_skeleton_md: '# {{title}}\n\n## One', guidance: '', expected_version: 1 });
    expect(first.version).toBe(2);
    await expect(updateSynthesisTemplate({ id: created.id, name: 'Stale', target_mode: 'plan', description: '', template_skeleton_md: '# {{title}}', guidance: '', expected_version: 1 })).rejects.toThrow(/changed since/);
    await expect(createSynthesisTemplate({ name: '   ', target_mode: 'plan', description: '', template_skeleton_md: '# x', guidance: '', expected_version: null })).rejects.toThrow(/name/i);
    await expect(createSynthesisTemplate({ name: 'Huge', target_mode: 'plan', description: '', template_skeleton_md: 'x'.repeat(20_001), guidance: '', expected_version: null })).rejects.toThrow();
    await deleteSynthesisTemplate(created.id);
  });

  it('keeps unknown placeholders visible and substitutes only title', () => {
    const rendered = renderTemplateSkeleton('# {{title}}\n\n## {{unknown}} {Title}', 'Example');
    expect(rendered).toContain('# Example');
    expect(rendered).toContain('{{unknown}}');
    expect(rendered).toContain('Example');
  });
});

describe('capture structure dialog', () => {
  it('previews before inserting, warns on existing content, and performs no model call', async () => {
    const user = userEvent.setup();
    const onInsert = vi.fn();
    render(<CaptureTemplateDialog onClose={() => {}} onInsert={onInsert} hasContent suggestedTitle="My reading" />);
    expect(await screen.findByText('Capture: Reading Note')).toBeInTheDocument();
    expect(screen.getByTestId('capture-template-existing-note')).toBeInTheDocument();
    const preview = screen.getByText(/Citation/);
    expect(preview).toBeInTheDocument();
    await user.click(screen.getByTestId('capture-template-insert'));
    expect(onInsert).toHaveBeenCalledTimes(1);
    const markdown = onInsert.mock.calls[0][0] as string;
    expect(markdown).toContain('# My reading');
    expect(markdown).toContain('## Citation');
  });
});

it('keeps Structure outside clipping ancestors, traps focus, and restores its opener on Escape', async () => {
  const user = userEvent.setup();
  const insert = vi.fn();
  function Harness() {
    const [open, setOpen] = useState(false);
    return <div data-testid="clipping-parent" style={{overflow: 'hidden', transform: 'translateX(1px)'}}>
      <button onClick={() => setOpen(true)}>Structure</button>
      {open && <CaptureTemplateDialog hasContent suggestedTitle="Existing page" onClose={() => setOpen(false)} onInsert={insert} />}
    </div>;
  }
  render(<Harness />);
  const opener = screen.getByRole('button', {name: 'Structure'});
  await user.click(opener);
  const dialog = screen.getByRole('dialog', {name: 'Insert an optional structure'});
  expect(screen.getByTestId('clipping-parent')).not.toContainElement(dialog);
  expect(dialog.parentElement?.parentElement).toBe(document.body);
  const close = screen.getByRole('button', {name: 'Close structure picker'});
  expect(close).toHaveFocus();
  await screen.findByText('Capture: Reading Note');
  expect(close).toHaveFocus();
  await user.tab({shift: true});
  expect(screen.getByRole('button', {name: 'Insert structure'})).toHaveFocus();
  await user.tab();expect(close).toHaveFocus();
  await user.keyboard('{Escape}');
  expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  expect(opener).toHaveFocus();expect(insert).not.toHaveBeenCalled();
});

it('leaves focus in the document after a Structure insertion', async () => {
  const user = userEvent.setup();
  function Harness() {
    const [open, setOpen] = useState(false);
    const editor = useRef<HTMLTextAreaElement>(null);
    return <><textarea ref={editor} aria-label="Document" defaultValue="Keep this text" />
      <button onClick={() => setOpen(true)}>Structure</button>
      {open && <CaptureTemplateDialog hasContent suggestedTitle="Existing page" onClose={() => setOpen(false)}
        onInsert={() => { editor.current?.focus(); setOpen(false); }} />}</>;
  }
  render(<Harness />);await user.click(screen.getByRole('button', {name: 'Structure'}));
  await screen.findByText('Capture: Reading Note');
  await user.click(screen.getByRole('button', {name: 'Insert structure'}));
  expect(screen.getByRole('textbox', {name: 'Document'})).toHaveFocus();
  expect(screen.getByRole('textbox', {name: 'Document'})).toHaveValue('Keep this text');
});

it('offers eight page starter examples with an inspectable structure in Settings', async () => {
  const user = userEvent.setup();
  render(<TemplateLibraryManager />);
  await screen.findByText('Research: Deep Dive');
  await user.click(screen.getByTestId('template-filter-capture'));
  const gallery = screen.getByRole('region', { name: 'Starter examples' });
  expect(within(gallery).getAllByRole('button')).toHaveLength(8);
  await user.click(within(gallery).getByRole('button', { name: /Preview example Page: Meeting notes/ }));
  expect(await screen.findByTestId('template-preview-body')).toHaveTextContent('Participants');
  expect(screen.getByTestId('template-preview-body')).toHaveTextContent('Follow-up');
  await user.click(screen.getByRole('button',{name:'Close preview'}));
  expect(within(gallery).getByRole('button',{name:/Preview example Page: Meeting notes/})).toHaveFocus();
});


it('inserts passive sections, checks and tables without replacing template text', async () => {
  vi.stubEnv('VITE_DEV_TEMPLATE_LIBRARY', '1');
  const user = userEvent.setup();
  render(<TemplateLibraryManager />);
  await user.click(await screen.findByTestId('template-new'));
  const body = screen.getByTestId('template-skeleton') as HTMLTextAreaElement;
  await user.clear(body);
  await user.type(body, 'Owner introduction');
  await user.click(screen.getByRole('button', { name: 'Add checklist' }));
  await user.click(screen.getByRole('button', { name: 'Add table' }));
  await user.click(screen.getByRole('button', { name: 'Add section' }));
  expect(body.value).toMatch(/^Owner introduction/);
  expect(body.value).toContain('- [ ] [First check]');
  expect(body.value).toContain('| Item | Notes |');
  expect(body.value).toContain('## [Section title]');
});

it('keeps experimental structure buttons off without the development opt-in', async () => {
  vi.stubEnv('VITE_DEV_TEMPLATE_LIBRARY', '0');
  const user = userEvent.setup(); render(<TemplateLibraryManager />);
  await user.click(await screen.findByTestId('template-new'));
  expect(screen.queryByRole('button', { name: 'Add checklist' })).not.toBeInTheDocument();
});

it('portals the template editor outside a clipping Settings container', async () => {
  const user = userEvent.setup();
  render(<div data-testid="settings-clip" style={{overflow:'hidden',transform:'translateZ(0)'}}><TemplateLibraryManager /></div>);
  await user.click(await screen.findByTestId('template-new'));
  expect(screen.getByTestId('settings-clip')).not.toContainElement(screen.getByRole('dialog', {name:'Create template'}));
  expect(screen.getByTestId('template-name')).toHaveFocus();
});
