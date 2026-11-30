/** Native speech input format: bounded mono 16 kHz PCM WAV. */
export function pcmToWav(samples: Float32Array, rate: number): Uint8Array {
  if(!Number.isFinite(rate)||rate<8000||rate>192000||samples.length/rate>120||!samples.length)throw new Error('Choose audio up to two minutes.');
  const count=Math.ceil(samples.length*16000/rate), out=new Uint8Array(44+count*2), view=new DataView(out.buffer);
  const text=(offset:number,value:string)=>{for(let i=0;i<value.length;i++)out[offset+i]=value.charCodeAt(i);};
  text(0,'RIFF');view.setUint32(4,out.length-8,true);text(8,'WAVE');text(12,'fmt ');view.setUint32(16,16,true);view.setUint16(20,1,true);view.setUint16(22,1,true);view.setUint32(24,16000,true);view.setUint32(28,32000,true);view.setUint16(32,2,true);view.setUint16(34,16,true);text(36,'data');view.setUint32(40,count*2,true);
  for(let i=0;i<count;i++){const at=i*rate/16000,from=Math.floor(at),f=at-from;const v=Math.max(-1,Math.min(1,(samples[from]||0)*(1-f)+(samples[Math.min(from+1,samples.length-1)]||0)*f));view.setInt16(44+i*2,v<0?v*32768:v*32767,true);}return out;
}
export async function decodeSpeechFile(file: File): Promise<Uint8Array> {
  if(file.size>6*1024*1024)throw new Error('Choose a dictation recording up to 6 MiB and two minutes.');
  const ctx=new AudioContext();try{const audio=await ctx.decodeAudioData(await file.arrayBuffer());if(audio.duration>120)throw new Error('Choose audio up to two minutes.');
    const mono=new Float32Array(audio.length);for(let c=0;c<audio.numberOfChannels;c++){const data=audio.getChannelData(c);for(let i=0;i<mono.length;i++)mono[i]+=data[i]/audio.numberOfChannels;}return pcmToWav(mono,audio.sampleRate);
  }finally{await ctx.close();}
}

/** Embedded media/object metadata is not spoken as page prose. */
export function pageSpeechText(doc: import('@tiptap/pm/model').Node, from: number, to: number): string {
  const parts:string[]=[];
  doc.nodesBetween(from,to,(node,position)=>{
    if(node.type.name==='codeBlock'&&['sthira-audio','sthira-object'].includes(String(node.attrs.language)))return false;
    if(node.isBlock&&parts.length&&parts.at(-1)!=='\n')parts.push('\n');
    if(node.isText&&node.text)parts.push(node.text.slice(Math.max(0,from-position),Math.min(node.nodeSize,to-position)));
    return true;
  });
  return parts.join('').trim();
}
