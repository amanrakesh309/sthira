import {cleanup,render,screen} from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import {afterEach,beforeEach,expect,it,vi} from 'vitest';
import {LocalSearchPanel} from '../components/LocalSearchPanel';
import {invoke} from '@tauri-apps/api/core';
vi.mock('../api/ipc',()=>({isTauri:true}));vi.mock('@tauri-apps/api/core',()=>({invoke:vi.fn()}));
beforeEach(()=>vi.mocked(invoke).mockReset());afterEach(cleanup);
it('shows real coverage and updates after an explicit index repair without claiming semantic retrieval',async()=>{
 vi.mocked(invoke).mockImplementation(async cmd=>cmd==='cmd_local_search_status'?{saved_items:3,indexed_items:2,stale_entries:1}:{saved_items:3,indexed_items:3,stale_entries:0});const user=userEvent.setup();render(<LocalSearchPanel/>);
 expect(await screen.findByText(/2 of 3 personal saved items indexed/)).toHaveTextContent('Needs attention');await user.click(screen.getByRole('button',{name:'Rebuild text index'}));expect(await screen.findByText(/3 of 3 personal saved items indexed/)).toHaveTextContent('Ready');expect(screen.getByRole('status')).toHaveTextContent('Saved pages and drafts were not changed');await user.click(screen.getByText('Search and AI answers'));expect(screen.getByText(/Semantic matching is not active/)).toBeVisible();
});
it('keeps failed status honest and offers a successful retry',async()=>{
 vi.mocked(invoke).mockRejectedValueOnce(new Error('Database unavailable')).mockResolvedValue({saved_items:0,indexed_items:0,stale_entries:0});const user=userEvent.setup();render(<LocalSearchPanel/>);await screen.findByRole('alert');expect(screen.queryByText(/Ready\./)).not.toBeInTheDocument();await user.click(screen.getByRole('button',{name:'Retry status'}));expect(await screen.findByText(/0 of 0 personal saved items indexed/)).toHaveTextContent('Ready');
});
