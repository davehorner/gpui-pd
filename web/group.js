import {safePath,zipFolder} from './patch-folder.js';
import {readArchiveFiles,validateArrangement} from './arrangement.js';
const enc=new TextEncoder(),dec=new TextDecoder('utf-8',{fatal:true});
export async function hash(bytes){return [...new Uint8Array(await crypto.subtle.digest('SHA-256',bytes))].map(v=>v.toString(16).padStart(2,'0')).join('');}
const lines=s=>s.match(/[^\n]*\n|[^\n]+$/g)??[];
async function identities(source){const counts=new Map(),hashes=await Promise.all(lines(source).map(text=>hash(enc.encode(text))));return hashes.map(value=>{const h=value.slice(0,16),n=counts.get(h)??0;counts.set(h,n+1);return h+'-'+n;});}
export async function difference(base,next){
 const a=lines(base),b=lines(next),ids=await identities(base),positions=new Map(),edits=[];a.forEach((s,k)=>{if(!positions.has(s))positions.set(s,[]);positions.get(s).push(k);});let i=0,j=0;
 while(i<a.length||j<b.length){if(i<a.length&&j<b.length&&a[i]===b[j]){i++;j++;continue;}const start=i,insert=[];let anchor;
  while(j<b.length){anchor=positions.get(b[j])?.find(k=>k>=i);if(anchor!==undefined)break;insert.push(b[j++]);}
  i=anchor??a.length;edits.push({after:start?ids[start-1]:null,remove:ids.slice(start,i),insert});
 }return edits;
}
export async function applyDifference(base,delta){
 const ids=await identities(base),rows=lines(base).map((text,i)=>({id:ids[i],text}));if(!Array.isArray(delta))throw Error('Invalid instance differences');
 for(const [n,e]of delta.entries()){const at=e.after===null?0:rows.findIndex(r=>r.id===e.after)+1;if(e.after!==null&&!at)throw Error('Unknown difference anchor');if(!Array.isArray(e.remove)||!Array.isArray(e.insert)||at+e.remove.length>rows.length||e.remove.some((id,k)=>rows[at+k].id!==id)||e.insert.some(s=>typeof s!=='string'))throw Error('Base patch does not match instance differences');rows.splice(at,e.remove.length,...e.insert.map((text,k)=>({id:`new-${n}-${k}`,text})));}
 return rows.map(r=>r.text).join('');
}
export async function encodeGroup(snapshot,assets,delivered=[]){
 const workspace=structuredClone(snapshot.workspace),available=new Map(),blobs=new Map(),bases={};
 for(const f of delivered)available.set(await hash(f.bytes),f.path);
 async function store(bytes){const sha256=await hash(bytes);if(available.has(sha256))return {sha256,delivered:available.get(sha256)};blobs.set('assets/'+sha256,bytes);return {sha256,blob:'assets/'+sha256};}
 for(const p of workspace.panes)for(const d of p.documents){const source=d.source,base=snapshot.bases[d.id]??source,id=await hash(enc.encode(base));bases[id]??=await store(enc.encode(base));delete d.source;d.base=id;d.differences=await difference(base,source);d.source_sha256=await hash(enc.encode(source));}
 const companions={};for(const f of assets){safePath(f.path);companions[f.path]=await store(f.bytes);}
 for(const f of workspace.folders)delete f.context;
 return {manifest:{format:'pd-group',version:1,id:snapshot.id,name:snapshot.name,workspace,bases,companions},blobs};
}
export async function decodeGroup(manifest,blobs,delivered=[]){
 if(manifest?.format!=='pd-group'||manifest.version!==1||typeof manifest.id!=='string'||typeof manifest.name!=='string')throw Error('Unsupported pd-group.json');
 const available=new Map();for(const f of delivered)available.set(await hash(f.bytes),f.bytes);
 async function resolve(r){let bytes;if(r.blob){safePath(r.blob);bytes=blobs.get(r.blob);if(!bytes)throw Error('Missing Group asset '+r.blob);}else{bytes=available.get(r.sha256);if(!bytes)throw Error(`Missing delivered asset ${r.delivered} (${r.sha256})`);}if(await hash(bytes)!==r.sha256)throw Error('Group asset checksum failed');return bytes;}
 const bases={};for(const [id,r]of Object.entries(manifest.bases)){const bytes=await resolve(r);if(await hash(bytes)!==id)throw Error('Base patch hash mismatch');bases[id]=dec.decode(bytes);}
 const workspace=structuredClone(manifest.workspace),memberBases={};
 for(const p of workspace.panes)for(const d of p.documents){if(!(d.base in bases))throw Error('Unknown Group base');const source=await applyDifference(bases[d.base],d.differences);if(await hash(enc.encode(source))!==d.source_sha256)throw Error('Instance source checksum failed');memberBases[d.id]=bases[d.base];d.source=source;delete d.base;delete d.differences;delete d.source_sha256;}
 validateArrangement(workspace);const files=[];for(const [path,r]of Object.entries(manifest.companions)){safePath(path);files.push({path,bytes:await resolve(r)});}
 return {workspace,files,bases:memberBases,id:manifest.id,name:manifest.name};
}
export function groupZip(encoded){const files=[{path:'pd-group.json',bytes:enc.encode(JSON.stringify(encoded.manifest,null,2))},...[...encoded.blobs].map(([path,bytes])=>({path,bytes}))];return zipFolder(files,'group');}
export function readGroupZip(buffer){const files=readArchiveFiles(buffer,'group'),raw=files.get('group/pd-group.json');if(!raw)throw Error('pd-group.json is missing');const blobs=new Map([...files].filter(([p])=>p.startsWith('group/assets/')).map(([p,b])=>[p.slice(6),b]));return {manifest:JSON.parse(dec.decode(raw)),blobs};}
