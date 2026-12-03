import { render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { AddToProjectModal } from '../components/AddToProjectModal';
const add = vi.hoisted(() => vi.fn().mockResolvedValue(undefined));
vi.mock('../api/ipc', () => ({ addArtifactToProject: add }));
it('selects a project by keyboard and attaches only after the separate confirmation', async () => {
  const user = userEvent.setup();
  render(<AddToProjectModal isOpen artifactId="qa-page" projects={[{ id: 'qa-project', name: 'Architecture', purpose: '', updated_at: 1000, pages: [], canvases: [] }]} onAdded={vi.fn()} onClose={vi.fn()} />);
  const project = screen.getByRole('button', { name: 'Select project Architecture' });
  project.focus(); await user.keyboard('{Enter}');
  expect(project).toHaveAttribute('aria-pressed', 'true');
  expect(add).not.toHaveBeenCalled();
  await user.click(screen.getByRole('button', { name: /^Add to Project$/ }));
  await waitFor(() => expect(add).toHaveBeenCalledWith('qa-page', 'qa-project'));
});
