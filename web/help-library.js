// Optional, catalog-first pd-help loader. No npm or downstream help staging.
import {fetchWithProgress,reportDownload} from './download-status.js';
const LIMIT=64*1024*1024;
const decoder=new TextDecoder('utf-8',{fatal:true});
const hash=async bytes=>[...new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))].map(n=>n.toString(16).padStart(2,'0')).join('');
async function storage(key,value){
  if(typeof indexedDB==='undefined')return null;
  return new Promise(resolve=>{const open=indexedDB.open('gpui-pd-help',1);open.onupgradeneeded=()=>open.result.createObjectStore('packs');open.onerror=()=>resolve(null);open.onsuccess=()=>{const db=open.result,tx=db.transaction('packs',value?'readwrite':'readonly'),request=value?tx.objectStore('packs').put(value,key):tx.objectStore('packs').get(key);request.onsuccess=()=>resolve(value??request.result??null);request.onerror=()=>resolve(null);tx.oncomplete=()=>db.close();};});
}
async function obtain(record,fetcher,cache,onProgress){
  if(!Number.isSafeInteger(record.bytes)||record.bytes<1||record.bytes>LIMIT||! /^[a-f0-9]{64}$/.test(record.sha256))throw Error('Invalid help release record');
  const stored=await cache(record.sha256);
  if(stored){const bytes=new Uint8Array(stored);if(bytes.length!==record.bytes||await hash(bytes)!==record.sha256)throw Error('Cached help hash mismatch');return bytes;}
  const response=await fetchWithProgress(record.browser_url??record.url,{fetcher,onProgress,totalBytes:record.bytes,label:record.file==='catalog.json'?'Downloading help index':`Downloading ${record.file.replace('help-','').replace('.zip','')} help`});
  let bytes;
  if(response.body?.getReader){const reader=response.body.getReader(),chunks=[];let length=0;while(true){const {value,done}=await reader.read();if(done)break;length+=value.length;if(length>record.bytes){await reader.cancel();throw Error('Help exceeds pinned size');}chunks.push(value);}bytes=new Uint8Array(length);let offset=0;for(const chunk of chunks){bytes.set(chunk,offset);offset+=chunk.length;}}
  else bytes=new Uint8Array(await response.arrayBuffer());
  if(bytes.length!==record.bytes||await hash(bytes)!==record.sha256)throw Error('Downloaded help hash mismatch');
  await cache(record.sha256,bytes);return bytes;
}
export async function unzipHelp(bytes){
  const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);let end=-1;
  for(let p=bytes.length-22;p>=Math.max(0,bytes.length-65557);p--)if(view.getUint32(p,true)===0x06054b50){end=p;break;}
  if(end<0)throw Error('Invalid help ZIP');
  const count=view.getUint16(end+10,true);let position=view.getUint32(end+16,true),total=0;const files=new Map();
  if(count>10000||view.getUint16(end+4,true)||view.getUint16(end+6,true))throw Error('Unsupported help ZIP');
  for(let i=0;i<count;i++){
    if(view.getUint32(position,true)!==0x02014b50)throw Error('Invalid help ZIP directory');
    const flags=view.getUint16(position+8,true),method=view.getUint16(position+10,true),compressed=view.getUint32(position+20,true),size=view.getUint32(position+24,true),nameLength=view.getUint16(position+28,true),extra=view.getUint16(position+30,true),comment=view.getUint16(position+32,true),local=view.getUint32(position+42,true);
    const name=decoder.decode(bytes.subarray(position+46,position+46+nameLength));position+=46+nameLength+extra+comment;total+=size;
    if(flags&1||total>LIMIT||name.includes('\\')||name.includes(':')||name.split('/').some(p=>!p||p==='.'||p==='..')||files.has(name))throw Error('Unsafe help ZIP member');
    if(view.getUint32(local,true)!==0x04034b50)throw Error('Invalid help ZIP member');
    const start=local+30+view.getUint16(local+26,true)+view.getUint16(local+28,true);if(start+compressed>bytes.length)throw Error('Truncated help ZIP');
    const payload=bytes.subarray(start,start+compressed);let data;
    if(method===0)data=payload;
    else if(method===8){const stream=new Blob([payload]).stream().pipeThrough(new DecompressionStream('deflate-raw'));data=new Uint8Array(await new Response(stream).arrayBuffer());}
    else throw Error('Unsupported help compression');
    if(data.length!==size)throw Error('Help size mismatch');files.set(name,data);
  }
  return files;
}
export async function createHelpLibrary({enabled=true,release,fetcher=fetch,cache=storage,onMetadata=()=>{},onProgress=reportDownload}={}){
  if(typeof enabled!=='boolean')throw Error('Help enabled must be boolean');
  const manager={examples:[],files:[],metadata:{schema_version:1,entries:[],search:{}},ensure:async()=>false};
  if(!enabled)return manager;
  const catalog=JSON.parse(decoder.decode(await obtain(release.catalog,fetcher,cache,onProgress)));
  if(catalog.version!==release.version)throw Error('Help catalog version mismatch');
  manager.examples=catalog.examples;
  if(new Set(manager.examples.map(e=>e.id)).size!==manager.examples.length||manager.examples.some(e=>!e.id||!e.name||!e.path))throw Error('Invalid named help IDs');
  const ids=new Set(manager.examples.map(e=>e.id));manager.metadata={...catalog.metadata,entries:catalog.metadata.entries.filter(e=>ids.has(e.id))};
  const entries=new Map(manager.metadata.entries.map(e=>[e.id,e])),loaded=new Set(),pending=new Map(),mounted=new Map();
  manager.ensure=async (example,{source='',files=[]}={})=>{
    let item=manager.examples.find(e=>e.id===example.id);
    if(!item&&needsElseAudio(source,name=>files.some(f=>f.path==='/pd/'+example.path.slice(0,example.path.lastIndexOf('/')+1)+name)))item={library:'else'};if(!item||loaded.has(item.library))return false;
    if(pending.has(item.library)){await pending.get(item.library);return true;}
    const task=(async()=>{
      const bytes=await obtain(release.packs[item.library],fetcher,cache,onProgress);
      const status={id:'help-open:'+item.library,label:'Opening '+item.library+' help',phase:'prepare'};onProgress(status);
      try{
      const archive=await unzipHelp(bytes);
      const manifest=JSON.parse(decoder.decode(archive.get('manifest.json')));
      if(manifest.version!==release.version||manifest.library!==item.library)throw Error('Help manifest mismatch');
      for(const file of manifest.files){const bytes=archive.get('assets/'+file.path);if(!bytes||bytes.length!==file.bytes||await hash(bytes)!==file.sha256)throw Error('Help companion hash mismatch');const path='/pd/'+file.path;if(mounted.has(path)&&mounted.get(path).sha256!==file.sha256)throw Error('Help companion conflict');mounted.set(path,{path,bytes,sha256:file.sha256});}
      const evidence=JSON.parse(decoder.decode(archive.get('metadata.json')));for(const e of evidence.entries)entries.set(e.id,e);
      manager.files=[...mounted.values()];manager.metadata={schema_version:1,entries:[...entries.values()],search:{...manager.metadata.search,...evidence.search}};
      loaded.add(item.library);onMetadata(manager.metadata);
      }finally{onProgress({...status,phase:'done'});}
    })();pending.set(item.library,task);try{await task;return true;}finally{pending.delete(item.library);}
  };
  return manager;
}

export function needsElseAudio(source,exists=()=>false){
  return ['voice.wav','stereo.wav'].some(name=>!exists(name)&&source.split(/[\s;]+/).includes(name));
}
