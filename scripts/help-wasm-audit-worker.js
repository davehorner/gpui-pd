// Isolated PCM audit worker. A supervisor terminates patches that hang.
let engine,files,lines=[];
self.onmessage=async({data})=>{
 try{
  if(data.kind==='init'){
   const url=URL.createObjectURL(new Blob([data.source],{type:'text/javascript'}));
   const {default:create}=await import(url);URL.revokeObjectURL(url);
   const module=await WebAssembly.compile(data.binary);
   engine=await create({instantiateWasm(imports,ready){const i=new WebAssembly.Instance(module,imports);ready(i,module);return i.exports;},print:()=>{},printErr:()=>{},onPdPrint:s=>{if(lines.length<10000)lines.push(s);}});
   if(engine._gpui_pd_init(48000)!==0)throw Error('Audio initialization failed');
   engine.FS.mkdirTree('/audit-empty');engine.FS.writeFile('/audit-empty/main.pd','#N canvas 0 0 100 100 12;\n');
   files=new Map(data.files.map(f=>[f.path,f.bytes]));
   const dirs=new Set();
   for(const [path,bytes] of files){const dir=path.slice(0,path.lastIndexOf('/'));engine.FS.mkdirTree(dir);engine.FS.writeFile(path,bytes);dirs.add(dir);}
   const add=engine.cwrap('libpd_add_to_search_path',null,['string']);
   for(const dir of ['/pd','/pd/extra','/pd/extensions','/pd/extensions/else','/pd/extensions/else/Abstractions/Audio','/pd/extensions/else/Abstractions/Control','/pd/extensions/else/Documentation/Extra-files','/pd/extensions/else/Documentation/Extra-files/audio','/pd/extensions/cyclone','/pd/extensions/cyclone/documentation/extra_files'])if(dirs.has(dir))add(dir);
   self.postMessage({kind:'ready'});return;
  }
  const example=data.example,path='/pd/'+example.path,bytes=files.get(path);
  if(!bytes)throw Error('Help source missing');
  lines=[];const dir=path.slice(0,path.lastIndexOf('/'));
  engine.FS.writeFile(dir+'/main.pd',bytes);
  const loaded=engine.cwrap('gpui_pd_open_at','number',['string'])(dir)===64;
  engine._gpui_pd_music_level(.55);
  let peak=0,nonfinite=0,sum=0;
  if(loaded)for(let block=0;block<750;block++){
   const start=engine._gpui_pd_render()>>2;
   for(let i=0;i<128;i++){const x=engine.HEAPF32[start+i];if(!Number.isFinite(x))nonfinite++;else{peak=Math.max(peak,Math.abs(x));sum+=x*x;}}
  }
  // Closing belongs to this patch's result, rather than blaming the next one.
  engine.cwrap('gpui_pd_open_at','number',['string'])('/audit-empty');
  const consoleLines=lines.join('').split('\n').filter(Boolean),errors=consoleLines.filter(s=>/^error:|couldn't create|can't take multichannel/.test(s));
  self.postMessage({kind:'result',id:example.id,library:example.library,loaded,completed:true,status:loaded&&!errors.length&&!nonfinite?'pass':'fail',audio:{frames:loaded?48000:0,peak,rms:Math.sqrt(sum/96000),nonfinite_samples:nonfinite},sound_behavior:peak>1e-6?'on_load':'no_sound_observed',console_message_count:consoleLines.length,console_error_count:errors.length,console:consoleLines});
 }catch(error){self.postMessage({kind:'result',id:data.example?.id,library:data.example?.library,status:'fail',completed:false,error:String(error),stack:error.stack,console:lines.join('').split('\n').filter(Boolean),sound_behavior:'unknown'});}
};
