// Dependency-free ZIP export. Companion bytes and relative paths remain unchanged.
const encoder=new TextEncoder();
export function safePath(name){
 if(typeof name!=="string"||!name||name.startsWith('/')||name.includes('\\')||name.includes(':')||name.includes('\0')||name.split('/').some(p=>!p||p==='.'||p==='..'))throw Error(`Invalid patch file path: ${name}`);
 return name;
}
export function folderFiles(files,directory,name,source,runtime=[]){
 safePath(name);if(name.includes('/'))throw Error('Expected a patch filename');
 if(!/^\/(pd|patches)(\/|$)/.test(directory)||directory.split('/').includes('..'))throw Error('Invalid patch directory');
 const prefix=directory.replace(/\/$/,'')+'/';const result=new Map();
 for(const file of files)if(file.path.startsWith(prefix))result.set(safePath(file.path.slice(prefix.length)),new Uint8Array(file.bytes));
 for(const file of runtime)if(file.path.startsWith(prefix)){
  const relative=safePath(file.path.slice(prefix.length));
  // The worklet writes an instrumented main.pd for its runtime. Never export that copy.
  if(relative==='main.pd')continue;
  result.set(relative,new Uint8Array(file.bytes));
 }
 result.set(name,encoder.encode(source));return [...result].map(([path,bytes])=>({path,bytes}));
}
const table=Uint32Array.from({length:256},(_,n)=>{for(let k=0;k<8;k++)n=n&1?0xedb88320^(n>>>1):n>>>1;return n>>>0;});
export function crc32(bytes){let crc=0xffffffff;for(const b of bytes)crc=table[(crc^b)&255]^(crc>>>8);return (crc^0xffffffff)>>>0;}
export function zipFolder(files,folder){
 safePath(folder);if(folder.includes('/'))throw Error('Expected one folder name');
 if(files.length>65535)throw Error('Too many files for ZIP export');
 const parts=[],central=[];let offset=0,centralSize=0;const seen=new Set();
 for(const file of files){const path=folder+'/'+safePath(file.path);if(seen.has(path))throw Error('Duplicate ZIP path');seen.add(path);
  const name=encoder.encode(path),bytes=new Uint8Array(file.bytes);if(name.length>65535||bytes.length>0xffffffff||offset+bytes.length>0xffffffff)throw Error('Patch folder exceeds ZIP limits');
  const crc=crc32(bytes);const local=new Uint8Array(30+name.length),v=new DataView(local.buffer);v.setUint32(0,0x04034b50,true);v.setUint16(4,20,true);v.setUint16(6,0x800,true);v.setUint16(12,33,true);v.setUint32(14,crc,true);v.setUint32(18,bytes.length,true);v.setUint32(22,bytes.length,true);v.setUint16(26,name.length,true);local.set(name,30);
  const record=new Uint8Array(46+name.length),r=new DataView(record.buffer);r.setUint32(0,0x02014b50,true);r.setUint16(4,20,true);r.setUint16(6,20,true);r.setUint16(8,0x800,true);r.setUint16(14,33,true);r.setUint32(16,crc,true);r.setUint32(20,bytes.length,true);r.setUint32(24,bytes.length,true);r.setUint16(28,name.length,true);r.setUint32(42,offset,true);record.set(name,46);
  parts.push(local,bytes);central.push(record);offset+=local.length+bytes.length;centralSize+=record.length;
 }
 const end=new Uint8Array(22),v=new DataView(end.buffer);v.setUint32(0,0x06054b50,true);v.setUint16(8,files.length,true);v.setUint16(10,files.length,true);v.setUint32(12,centralSize,true);v.setUint32(16,offset,true);
 return new Blob([...parts,...central,end],{type:'application/zip'});
}
export async function saveZip(blob,name){
 const bridge=globalThis.PdDeviceWindow;
 if(bridge?.beginPatchExport){
  bridge.beginPatchExport(name);
  try{const bytes=new Uint8Array(await blob.arrayBuffer());for(let offset=0;offset<bytes.length;offset+=32768){const chunk=bytes.subarray(offset,offset+32768);let binary='';for(const b of chunk)binary+=String.fromCharCode(b);bridge.appendPatchExport(btoa(binary));}return JSON.parse(bridge.finishPatchExport());}
  catch(error){bridge.cancelPatchExport();throw error;}
 }
 const url=URL.createObjectURL(blob);try{const a=document.createElement('a');a.href=url;a.download=name;a.click();}finally{setTimeout(()=>URL.revokeObjectURL(url),30000);}
 return {name,download:true};
}
