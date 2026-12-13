// Render the unchanged released help patches with the actual browser engine.
import assert from 'node:assert/strict';
import {readFile,readdir} from 'node:fs/promises';
import {resolve,relative,join} from 'node:path';
import {pathToFileURL} from 'node:url';
import {LiveEngine} from '../crates/pd-runtime/web/live-engine.js';
const directory=resolve(process.argv[2]??'web/engine');
const {default:create}=await import(pathToFileURL(join(directory,'pd-engine.js')));
const module=await WebAssembly.compile(await readFile(join(directory,'pd-engine.wasm')));
let lines=[];
const engine=await create({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},print:()=>{},printErr:()=>{},onPdPrint:s=>lines.push(s)});
assert.equal(engine._gpui_pd_init(48000),0);
const root=resolve('target/pd-help/files'),files=[];
for(const entry of await readdir(root,{recursive:true,withFileTypes:true}))if(entry.isFile()){
 const path=join(entry.parentPath,entry.name);files.push({path:'/pd/'+relative(root,path).replaceAll('\\','/'),bytes:await readFile(path)});
}
new LiveEngine(engine).mount(files);
const open=engine.cwrap('gpui_pd_open_at','number',['string']);
for(const path of ['doc/5.reference/osc~-help.pd','extensions/else/Documentation/Help-files/sine~-help.pd','extensions/cyclone/documentation/help_files/cycle~-help.pd']){
 lines=[];const directory='/pd/'+path.slice(0,path.lastIndexOf('/'));
 engine.FS.writeFile(directory+'/main.pd',engine.FS.readFile('/pd/'+path));
 assert.equal(open(directory),64);
 const outputs=engine._gpui_pd_music_level(.55);
 let peak=0;for(let block=0;block<1500;block++){const start=engine._gpui_pd_render()>>2;for(const sample of engine.HEAPF32.subarray(start,start+128)){assert(Number.isFinite(sample));peak=Math.max(peak,Math.abs(sample));}}
 const consoleLines=lines.join('').split('\n');const errors=consoleLines.flatMap((s,i)=>/couldn't create|error:/.test(s)?[consoleLines[i-1],s]:[]);
 console.log(JSON.stringify({path,outputs,peak,errors}));
 assert(outputs>0,path+': audition output must be initialized');
 assert(peak>1e-5,path+': expected stereo audio');
}
console.log('PASS: Vanilla, ELSE and Cyclone help produce finite stereo PCM with the browser engine');
