import { act, fireEvent, render, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, expect, it, vi } from 'vitest';
import { FocusView } from '../components/FocusView';
import { richEditor } from './editor-helpers';

const invoke=vi.hoisted(()=>vi.fn());
vi.mock('@tauri-apps/api/core',()=>({invoke}));
vi.mock('../api/ipc',async original=>({...await original<typeof import('../api/ipc')>(),isTauri:true}));
const source={id:'source',artifact_type:'note',authorship:'user',title:'Source',content_md:'# Source\n\nBefore attachment.\n\nAfter attachment.',content_hash:'hash',version:1,is_unfinished_draft:false,created_at:1000,updated_at:1000};
const ids={image:'a'.repeat(64)+'.png',audio:'b'.repeat(64)+'.wav'};
let saved={...source};
beforeEach(()=>{
  invoke.mockReset();saved={...source};vi.stubEnv('VITE_STHIRA_PUBLIC_BETA','');
  URL.createObjectURL=vi.fn(()=> 'blob:qa-media');URL.revokeObjectURL=vi.fn();
  invoke.mockImplementation(async (command,args)=>{
    switch(command){
      case 'cmd_get_artifact_context':return {artifact:saved,project_id:null,project_ids:[],epistemic_nodes:[],pending_proposals:[]};
      case 'cmd_get_provider_catalog':case 'cmd_list_object_types':case 'cmd_get_type_templates':case 'cmd_get_workspace_connections':return [];
      case 'cmd_save_artifact':saved={...saved,content_md:args.contentMd,title:args.title};return saved;
      case 'cmd_import_page_media':return {id:ids[args.expectedKind as keyof typeof ids],mime:args.expectedKind==='image'?'image/png':'audio/wav',kind:args.expectedKind,bytes:12};
      case 'cmd_read_page_media':return {info:{id:args.id,mime:args.id.endsWith('.png')?'image/png':'audio/wav',kind:args.id.endsWith('.png')?'image':'audio',bytes:12},dataBase64:btoa('fixture data')};
      default:return null;
    }
  });
});
afterEach(()=>vi.unstubAllEnvs());
async function open(kind:'image'|'audio',keyboard=false){
  render(<FocusView artifactId="source" onBack={vi.fn()} onOpenCanvas={vi.fn()}/>);
  const element=await screen.findByRole('textbox',{name:'Document content'}),editor=richEditor(element);
  let position=0;editor.state.doc.descendants((node,pos)=>{if(node.isText&&node.text==='Before attachment.')position=pos+node.nodeSize;});
  act(()=>{editor.commands.setTextSelection(position);editor.commands.insertContent(` /${kind}`);});
  const command=await screen.findByTestId(`slash-cmd-${kind}`);
  if(keyboard)fireEvent.keyDown(element,{key:'Enter'});else await userEvent.setup().click(command);
  return editor;
}
function choose(kind:'image'|'audio'){
  const file=new File(['fixture'],kind==='image'?'photo.png':'interview.wav');
  Object.defineProperty(file,'arrayBuffer',{value:async()=>new Uint8Array([1,2,3]).buffer});
  fireEvent.change(screen.getByLabelText(`Choose ${kind} attachment`),{target:{files:[file]}});
}
it.each([['image',''],['audio',''],['image','1'],['audio','1']] as const)('inserts /%s at its original position in beta=%s and supports Undo/Redo',async(kind,beta)=>{
  vi.stubEnv('VITE_STHIRA_PUBLIC_BETA',beta);
  const editor=await open(kind,kind==='audio');
  expect(screen.queryByRole('button',{name:'Image'})).not.toBeInTheDocument();
  expect(screen.queryByRole('button',{name:'Audio'})).not.toBeInTheDocument();
  expect(editor.getMarkdown()).toContain('/'+kind);
  choose(kind);
  await waitFor(()=>expect(editor.getMarkdown()).toContain(ids[kind]));
  const markdown=editor.getMarkdown();
  expect(markdown).not.toContain('/'+kind);
  expect(markdown.indexOf('Before attachment.')).toBeLessThan(markdown.indexOf(ids[kind]));
  expect(markdown.indexOf(ids[kind])).toBeLessThan(markdown.indexOf('After attachment.'));
  act(()=>editor.commands.undo());expect(editor.getMarkdown()).not.toContain(ids[kind]);
  expect(editor.getMarkdown()).toContain('After attachment.');
  act(()=>editor.commands.redo());expect(editor.getMarkdown()).toContain(ids[kind]);
});
it('leaves slash text untouched on cancellation and failed import, then retries',async()=>{
  const editor=await open('image'),original=editor.getMarkdown();
  fireEvent.change(screen.getByLabelText('Choose image attachment'),{target:{files:[]}});
  expect(editor.getMarkdown()).toBe(original);
  expect(invoke).not.toHaveBeenCalledWith('cmd_import_page_media',expect.anything());
  const implementation=invoke.getMockImplementation()!;
  invoke.mockImplementation((command,args)=>command==='cmd_import_page_media'?Promise.reject(new Error('Invalid image fixture')):implementation(command,args));
  choose('image');expect(await screen.findByRole('alert')).toHaveTextContent('Invalid image fixture');
  expect(editor.getMarkdown()).toBe(original);
  invoke.mockImplementation(implementation);
  // The inline + reopens the existing slash command without duplicating it.
  await userEvent.setup().click(screen.getByRole('button',{name:'Insert block'}));
  await userEvent.setup().click(screen.getByTestId('slash-cmd-image'));
  choose('image');await waitFor(()=>expect(editor.getMarkdown()).toContain(ids.image));
  expect(editor.getMarkdown()).not.toContain('/image');
});
