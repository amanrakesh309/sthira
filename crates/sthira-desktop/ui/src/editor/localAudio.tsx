import { Node, mergeAttributes } from '@tiptap/core';
import { NodeViewWrapper, ReactNodeViewRenderer, type NodeViewProps } from '@tiptap/react';
import { MediaAsset } from '../components/MediaAsset';
import { parseAudioBlock } from '../api/pageMedia';

/** Audio is an opaque document block; its storage metadata is never editable prose. */
export const LocalAudio = Node.create({
  name:'localAudio',group:'block',atom:true,
  addAttributes:()=>({id:{default:''},label:{default:'Audio'}}),
  parseHTML:()=>[{tag:'div[data-sthira-audio]',getAttrs:element=>({id:element.getAttribute('data-media-id')||'',label:element.getAttribute('data-label')||'Audio'})}],
  renderHTML:({node,HTMLAttributes})=>['div',mergeAttributes(HTMLAttributes,{'data-sthira-audio':'','data-media-id':node.attrs.id,'data-label':node.attrs.label})],
  addNodeView(){return ReactNodeViewRenderer(({node}:NodeViewProps)=><NodeViewWrapper className="document-embedded-block" contentEditable={false}><MediaAsset id={String(node.attrs.id)} label={String(node.attrs.label)} kind="audio"/></NodeViewWrapper>);},
  markdownTokenName:'sthiraAudio',
  markdownTokenizer:{
    name:'sthiraAudio',level:'block',start:'```sthira-audio',
    tokenize(source){const match=source.match(/^```sthira-audio[ \t]*\r?\n([\s\S]*?)\r?\n```(?:\r?\n|$)/);if(!match||!parseAudioBlock(match[1]))return undefined;return{type:'sthiraAudio',raw:match[0],text:match[1]};},
  },
  parseMarkdown:(token,helpers)=>{const audio=parseAudioBlock(token.text||'');return audio?helpers.createNode('localAudio',audio):[];},
  renderMarkdown:node=>'```sthira-audio\n'+JSON.stringify({id:node.attrs?.id,label:node.attrs?.label})+'\n```',
});
