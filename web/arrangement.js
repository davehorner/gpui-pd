import {safePath,zipFolder,crc32} from './patch-folder.js';
const enc=new TextEncoder(),dec=new TextDecoder('utf-8',{fatal:true});
const LIMIT=512*1024*1024;
export function readArchiveFiles(buffer,root="arrangement"){
 const bytes=new Uint8Array(buffer),v=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);let end=-1;
 for(let at=bytes.length-22;at>=Math.max(0,bytes.length-65557);at--)if(v.getUint32(at,true)===0x06054b50&&at+22+v.getUint16(at+20,true)===bytes.length){end=at;break;}
 if(end<0)throw Error('Invalid arrangement ZIP');if(v.getUint16(end+4,true)||v.getUint16(end+6,true))throw Error('Split ZIP archives are not supported');
 const count=v.getUint16(end+10,true);let offset=v.getUint32(end+16,true),total=0;const files=new Map(),seen=new Set();if(count>20000)throw Error('Too many arrangement files');
 for(let i=0;i<count;i++){
  if(offset+46>bytes.length||v.getUint32(offset,true)!==0x02014b50)throw Error('Invalid ZIP directory');
  const method=v.getUint16(offset+10,true),size=v.getUint32(offset+24,true),packed=v.getUint32(offset+20,true),n=v.getUint16(offset+28,true),extra=v.getUint16(offset+30,true),comment=v.getUint16(offset+32,true),local=v.getUint32(offset+42,true);
  const path=dec.decode(bytes.subarray(offset+46,offset+46+n));offset+=46+n+extra+comment;
  if(method!==0||packed!==size||v.getUint16(offset-46-n-extra-comment+8,true)&1)throw Error('Open an arrangement ZIP saved by gpui-pd (stored ZIP required)');
  if(path.endsWith('/'))continue;safePath(path);if(!path.startsWith(root+'/')||seen.has(path))throw Error('Invalid or duplicate arrangement path');seen.add(path);
  total+=size;if(total>LIMIT||local+30>bytes.length||v.getUint32(local,true)!==0x04034b50)throw Error('Arrangement is too large or corrupt');
  const start=local+30+v.getUint16(local+26,true)+v.getUint16(local+28,true);if(start+size>bytes.length)throw Error('Truncated arrangement file');const data=bytes.subarray(start,start+size);
  // Check against the matching central-directory entry, independently of local headers.
  const central=offset-46-n-extra-comment;if(crc32(data)!==v.getUint32(central+16,true))throw Error('Arrangement checksum failed');if(root!=='arrangement'||path==='arrangement/arrangement.json'||path.startsWith('arrangement/assets/'))files.set(path,data.slice());
 }
 return files;
}
export function readArrangementZip(buffer){
 const files=readArchiveFiles(buffer);
 const manifest=files.get('arrangement/arrangement.json');if(!manifest)throw Error('Arrangement manifest is missing');const arrangement=JSON.parse(dec.decode(manifest));validateArrangement(arrangement);files.delete('arrangement/arrangement.json');return {arrangement,files};
}
export function validateArrangement(a){
 if(a?.format!=='gpui-pd-arrangement'||a.version!==1||!Array.isArray(a.panes)||!a.panes.length||a.panes.length>256||!Array.isArray(a.folders)||a.folders.length>1024)throw Error('Unsupported arrangement format');
 const folders=new Set(a.folders.map(f=>f.id)),keys=new Set(),ids=new Set();if(folders.size!==a.folders.length)throw Error('Duplicate companion folder');
 for(const p of a.panes){if(!Number.isSafeInteger(p.key)||keys.has(p.key)||!Array.isArray(p.documents)||!p.documents.length||p.documents.filter(d=>d.active).length!==1)throw Error('Invalid document pane');keys.add(p.key);for(const d of p.documents){safePath(d.name);if(d.name.includes('/')||ids.has(d.id)||typeof d.source!=='string'||d.folder!==null&&!folders.has(d.folder))throw Error('Invalid arrangement document');ids.add(d.id);}}
 if(!keys.has(a.active))throw Error('Missing arrangement root or active pane');
}
export function arrangementZip(arrangement,assets){
 validateArrangement(arrangement);const portable=structuredClone(arrangement);for(const f of portable.folders)delete f.context;
 const files=[{path:'arrangement.json',bytes:enc.encode(JSON.stringify(portable,null,2))},...assets.map(f=>({path:'assets/'+safePath(f.path),bytes:f.bytes}))];
 for(const p of portable.panes)for(const [index,d]of p.documents.entries())files.push({path:`documents/${p.key}/${index}/${safePath(d.name)}`,bytes:enc.encode(d.source)});
 if(files.reduce((n,f)=>n+f.bytes.length,0)>LIMIT)throw Error('Arrangement exceeds 512 MiB');return zipFolder(files,'arrangement');
}
export function mountArrangement(bundle,root,consume=false){
 const a=consume?bundle.arrangement:structuredClone(bundle.arrangement),mounted=[];
 for(const [path,bytes]of bundle.files)if(path.startsWith('arrangement/assets/'))mounted.push({path:root+'/'+path.slice('arrangement/assets/'.length),bytes});
 let empty=Math.max(0,...a.folders.map(f=>f.id))+1;
 if(a.panes.some(p=>p.documents.some(d=>d.folder===null))){a.folders.push({id:empty});for(const p of a.panes)for(const d of p.documents)if(d.folder===null)d.folder=empty;}
 for(const f of a.folders)f.context=JSON.stringify({patchDirectory:root+'/'+f.id,currentExample:null});
 return {arrangement:a,files:mounted};
}

// Replacing the whole workspace must not retain every prior archive in later worklets.
export function replaceArrangementAssets(embedded,library,pack,files){
 const previous=embedded.slice(),oldFiles=library.files;
 embedded.splice(0,embedded.length,...embedded.filter(p=>!p.arrangement),{...pack,arrangement:true});
 library.files=oldFiles.filter(f=>!/^\/pd\/(arrangements|groups)\//.test(f.path)).concat(files);
 return ()=>{embedded.splice(0,embedded.length,...previous);library.files=oldFiles;};
}
