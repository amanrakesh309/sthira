import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { expect, it, vi } from 'vitest';
import { FormattedMarkdownView } from '../components/FormattedMarkdownView';
it('presents read-only checklist items as unavailable rather than no-op actions', () => {
  render(<FormattedMarkdownView content="- [ ] Verify the source" />);
  expect(screen.getByRole('checkbox', {name:'Verify the source'})).toBeDisabled();
});
it('lets keyboard users toggle an editable checklist through its labelled native control', async () => {
  const toggle=vi.fn(),user=userEvent.setup();
  render(<FormattedMarkdownView content="- [ ] Verify the source" onToggleCheckbox={toggle}/>);
  const checkbox=screen.getByRole('checkbox',{name:'Verify the source'});
  checkbox.focus();await user.keyboard(' ');
  expect(toggle).toHaveBeenCalledWith(0);
});
