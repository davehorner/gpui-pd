// This controller is shared by the AudioWorklet and the dependency-free tests.
// Editing never calls gpui_pd_open except for an explicit document replacement.
const wireKey=w=>`${w.from}:${w.outlet}>${w.to}:${w.inlet}`;
function signature(node){
  const atoms=node.text.match(/(?:\\[\s\S]|[^\s\\])+/g)||[],name=atoms[0];
  const savedValue={tgl:13,hsl:17,vsl:17,nbx:17,hradio:15,vradio:15}[name];
  if(node.kind==='obj'&&savedValue!==undefined&&atoms.length>savedValue)atoms[savedValue]='<runtime-value>';
  return `${node.kind}:${atoms.join(' ')}`;
}
const isIO=node=>node.kind==='obj'&&/^(inlet|outlet)~?$/.test(node.text);
export class LiveEngine {
  constructor(engine){
    this.engine=engine;this.document=null;this.views=new Map();this.bindings=new Map();this.peakBindings=new Map();this.arrays=new Map();this.failed=false;this.runtimeArrays=new Set();
    const wrap=(name,args)=>engine.cwrap(name,'number',args);
    this.api={open:wrap('gpui_pd_open',[]),openAt:wrap('gpui_pd_open_at',['string']),begin:wrap('gpui_pd_begin',[]),end:wrap('gpui_pd_end',[]),
      register:wrap('gpui_pd_register',['number','number','number']),create:wrap('gpui_pd_create',['number','number','string']),
      bridge:wrap('gpui_pd_bridge',['number','number']),remove:wrap('gpui_pd_remove',['number']),
      wire:wrap('gpui_pd_wire',['number','number','number','number','number']),move:wrap('gpui_pd_move',['number','number','number']),
      rename:wrap('gpui_pd_rename_canvas',['number','string']),canvas:wrap('gpui_pd_canvas_message',['number','string','string']),
      arrayConfig:wrap('gpui_pd_array_config',['number','string','number','number']),arraySize:wrap('gpui_pd_array_size',['number']),
      arrayRead:wrap('gpui_pd_array_read',['number','number','number']),arrayWrite:wrap('gpui_pd_array_write',['number','number','number']),
      bind:wrap('libpd_bind',['string']),
      viewSnapshot:engine.cwrap('gpui_pd_view_snapshot','string',['number']),gopReset:wrap('gpui_pd_gop_reset',[]),gopSnapshot:engine.cwrap('gpui_pd_gop_snapshot','string',[]),gopValues:wrap('gpui_pd_gop_values',[]),
    };
  }
  mount(files){
    this.companionFiles??=new Map();
    for(const file of files){if(!file.path.startsWith('/pd/')||file.path.split('/').includes('..'))throw new Error('Invalid library asset path');const parent=file.path.slice(0,file.path.lastIndexOf('/'));this.engine.FS.mkdirTree(parent);this.engine.FS.writeFile(file.path,file.bytes);if(file.path.endsWith('.txt')&&file.sha256&&file.bytes.length<=131072)this.companionFiles.set(file.path,{sha256:file.sha256,last:new Uint8Array(file.bytes)});}
    const search=this.engine.cwrap('libpd_add_to_search_path',null,['string']);
    this.searchPaths??=new Set();
    for(const path of ['/pd/extra','/pd/doc/3.audio.examples','/pd/doc/7.stuff/synth','/pd/runtime-extensions','/pd/runtime-extensions/else','/pd/runtime-extensions/cyclone','/pd/extensions/else/Documentation/Extra-files','/pd/extensions/else/Documentation/Extra-files/audio','/pd/extensions/cyclone/documentation/extra_files'])if(!this.searchPaths.has(path)){search(path);this.searchPaths.add(path);}
  }
  check(result,operation){if(result<0)throw new Error(`${operation} failed (${result})`);return result;}
  validate(doc){
    const ids=new Set();
    for(const node of doc.nodes){if(!Number.isSafeInteger(node.id)||node.id<1||ids.has(node.id)||node.parent&&node.parent!==doc.scope&&!ids.has(node.parent))throw new Error('Invalid stable node IDs or canvas order');ids.add(node.id);}
    for(const wire of doc.wires)if(!ids.has(wire.from)||!ids.has(wire.to))throw new Error('Wire references a missing stable ID');
  }
  unbind(id){const binding=this.bindings.get(id);if(binding){this.engine._libpd_unbind(binding);this.bindings.delete(id);}const peak=this.peakBindings.get(id);if(peak){this.engine._libpd_unbind(peak);this.peakBindings.delete(id);}const array=this.arrays.get(id);if(array?.pointer)this.engine._free(array.pointer);this.arrays.delete(id);}
  bridge(node){
    if(node.flags&82)this.runtimeArrays.add(node.id);
    if(node.flags&5)this.bindings.set(node.id,this.api.bind(`__gpui_out_${node.id}`));
    if(node.flags&4)this.peakBindings.set(node.id,this.api.bind(`__gpui_out_${node.id}_peak`));
    this.check(this.api.bridge(node.id,node.flags),`Bridge ${node.id}`);
  }
  wire(w,connect,errors){const result=this.api.wire(w.from,w.outlet,w.to,w.inlet,connect?1:0);if(result<0){errors.push(`Connection ${wireKey(w)} rejected by Pd (${result})`);return false;}return true;}
  refreshArrays(doc){
    const ids=new Set([...doc.nodes.filter(n=>n.kind==='array'||(n.flags&82)!==0).map(n=>n.id),...this.runtimeArrays]);
    for(const[id,array]of this.arrays)if(!ids.has(id)){if(array.pointer)this.engine._free(array.pointer);this.arrays.delete(id);}
    for(const id of ids){const length=this.api.arraySize(id);const previous=this.arrays.get(id);if(previous?.length===length)continue;if(previous?.pointer)this.engine._free(previous.pointer);this.arrays.set(id,{length,pointer:length>0&&length<=1000000?this.engine._malloc(length*4):0});}
  }
  clearGops(){
    for(const id of [...this.bindings.keys()])if(id>=0x80000000)this.unbind(id);
    for(const id of [...this.arrays.keys()])if(id>=0x80000000)this.unbind(id);
    this.runtimeArrays.clear();this.api.gopReset();this.gops=[];
  }
  refreshGops(){
    this.gops=JSON.parse(this.api.gopSnapshot());
    for(const view of this.gops)for(const control of view.controls)if(control.id){
      if(control.flags&82)this.runtimeArrays.add(control.id);
      if(control.flags&5&&!this.bindings.has(control.id))this.bindings.set(control.id,this.api.bind(`__gpui_out_${control.id}`));
      if(control.flags&4&&!this.peakBindings.has(control.id))this.peakBindings.set(control.id,this.api.bind(`__gpui_out_${control.id}_peak`));
    }
    this.api.gopValues();
  }
  openView(id){
    const view=JSON.parse(this.api.viewSnapshot(id));if(!Array.isArray(view.nodes))throw new Error('Canvas is no longer available');
    for(const control of [...view.nodes,...view.gops.flatMap(v=>v.controls)]){
      if(control.flags&82)this.runtimeArrays.add(control.id);
      if(control.flags&5&&!this.bindings.has(control.id))this.bindings.set(control.id,this.api.bind(`__gpui_out_${control.id}`));
      if(control.flags&4&&!this.peakBindings.has(control.id))this.peakBindings.set(control.id,this.api.bind(`__gpui_out_${control.id}_peak`));
    }this.api.gopValues();return view;
  }
  load(doc){
    this.validate(doc);for(const id of [...this.bindings.keys()])this.unbind(id);for(const id of [...this.arrays.keys()])this.unbind(id);
    const directory=doc.directory??'/patches';
    if(!directory.startsWith('/')||directory.split('/').includes('..'))throw new Error('Invalid patch directory');
    this.engine.FS.mkdirTree(directory);this.engine.FS.writeFile(`${directory}/main.pd`,doc.source);
    if(this.api.openAt(directory)!==64)throw new Error('Pd could not open the document');
    this.views.clear();this.failed=false;const errors=[];
    this.check(this.api.begin(),'Begin initial registration');
    try{
      // Register all original indices before appending hidden feedback objects.
      for(const node of doc.nodes)this.check(this.api.register(node.id,node.parent,node.index),`Register ${node.id}`);
      for(const node of doc.nodes)this.bridge(node);
      const wires=doc.wires.filter(w=>this.wire(w,true,errors));this.document={...doc,wires};this.refreshArrays(doc);this.refreshGops();
    }catch(error){this.failed=true;throw error;}finally{this.api.end();}
    return {created:doc.nodes.length,removed:0,replaced:0,errors,reloaded:true};
  }
  adoptView(doc){this.validate(doc);if(!doc.scope)throw new Error('Missing abstraction owner');this.views.set(doc.scope,doc);}
  syncView(doc){const old=this.views.get(doc.scope);if(!old)throw new Error('Open the abstraction before editing it');const root=this.document;this.document=old;try{const result=this.sync(doc);this.views.set(doc.scope,this.document);return result;}finally{this.document=root;}}
  sync(doc){
    this.validate(doc);if(doc.replace_document)return this.load(doc);
    if(!this.document||this.failed)throw new Error('The live editor needs a document loaded before syncing');
    if(!doc.scope){this.clearGops();this.views.clear();}
    const old=this.document,oldMap=new Map(old.nodes.map(n=>[n.id,n])),next=new Map(doc.nodes.map(n=>[n.id,n]));
    const replaced=new Set();
    for(const n of doc.nodes){const previous=oldMap.get(n.id);if(!previous)continue;
      if(n.parent!==previous.parent || n.kind!==previous.kind || !['restore','array'].includes(n.kind)&&signature(n)!==signature(previous))replaced.add(n.id);
      if(replaced.has(n.parent))replaced.add(n.id);
    }
    const removed=new Set(old.nodes.filter(n=>!next.has(n.id)||replaced.has(n.id)).map(n=>n.id));
    const created=doc.nodes.filter(n=>!oldMap.has(n.id)||replaced.has(n.id));
    const ioChanged=old.nodes.some(n=>isIO(n)&&(removed.has(n.id)||next.get(n.id)?.x!==n.x))||created.some(isIO);
    // Pd delivers fanout in connection order. Reconnecting just a replaced
    // destination would move it behind its siblings, changing message order.
    const groupKey=w=>`${w.from}:${w.outlet}`;
    const groups=wires=>{const result=new Map();for(const w of wires){const key=groupKey(w);if(!result.has(key))result.set(key,[]);result.get(key).push(wireKey(w));}return result;};
    const before=groups(old.wires),after=groups(doc.wires),rebuild=new Set();
    for(const key of new Set([...before.keys(),...after.keys()]))if(ioChanged||JSON.stringify(before.get(key))!==JSON.stringify(after.get(key)))rebuild.add(key);
    for(const w of old.wires)if(removed.has(w.from)||removed.has(w.to))rebuild.add(groupKey(w));
    for(const w of doc.wires)if(replaced.has(w.from)||replaced.has(w.to))rebuild.add(groupKey(w));
    const targets=new Set(doc.wires.map(wireKey));
    const disconnect=old.wires.filter(w=>rebuild.has(groupKey(w)));
    const connect=doc.wires.filter(w=>rebuild.has(groupKey(w)));
    const structural=created.length||removed.size||disconnect.length||connect.length||doc.restore_arrays||doc.nodes.some(n=>n.kind==='array'&&oldMap.get(n.id)?.text!==n.text);
    const errors=[];
    if(structural)this.check(this.api.begin(),'Begin live edit');
    try{
      for(const w of disconnect)this.wire(w,false,errors);
      for(const n of [...old.nodes].reverse())if(removed.has(n.id)){this.unbind(n.id);this.check(this.api.remove(n.id),`Delete ${n.id}`);}
      for(const n of created){this.check(this.api.create(n.id,n.parent,n.fragment),`Create ${n.id}`);this.bridge(n);}
      for(const n of doc.nodes){
        const previous=oldMap.get(n.id);if(!previous||replaced.has(n.id))continue;
        if(n.x!==previous.x||n.y!==previous.y)this.check(this.api.move(n.id,Math.round(n.x),Math.round(n.y)),`Move ${n.id}`);
        if(n.kind==='restore'&&n.text!==previous.text){const name=n.text.replace(/^pd\s*/, '')||'subpatch';this.check(this.api.rename(n.id,name),`Rename canvas ${n.id}`);}
        if(n.kind==='array'&&n.text!==previous.text){const[name,length,_type,flags]=n.text.split(/\s+/);this.check(this.api.arrayConfig(n.id,name,Number(length),Number(flags)),`Configure array ${n.id}`);}
      }
      const oldCanvases=new Map(old.canvases.map(c=>[c.id,JSON.stringify(c.extra)]));
      for(const canvas of doc.canvases)if(oldCanvases.get(canvas.id)!==JSON.stringify(canvas.extra)){
        for(const record of canvas.extra)if(record.startsWith('#X coords '))this.check(this.api.canvas(canvas.id,'coords',record.slice(10)),`Canvas coordinates ${canvas.id}`);
      }
      const applied=new Map(old.wires.filter(w=>!disconnect.includes(w)&&targets.has(wireKey(w))).map(w=>[wireKey(w),w]));
      for(const w of connect)if(this.wire(w,true,errors))applied.set(wireKey(w),w);
      if(doc.restore_arrays)for(const n of doc.nodes)if(n.kind==='array'&&n.data&&!created.some(c=>c.id===n.id)){
        const pointer=this.engine._malloc(n.data.length*4);try{this.engine.HEAPF32.set(n.data,pointer>>2);this.check(this.api.arrayWrite(n.id,pointer,n.data.length),`Restore array ${n.id}`);}finally{this.engine._free(pointer);}
      }
      this.document={...doc,wires:doc.wires.filter(w=>applied.has(wireKey(w)))};this.refreshArrays(doc);this.refreshGops();
    }catch(error){this.failed=true;throw error;}finally{if(structural)this.api.end();}
    return {created:created.length,removed:removed.size,replaced:replaced.size,errors,reloaded:false};
  }
  changedCompanions(post){
    for(const [path,file] of this.companionFiles??[]){
      let bytes;try{bytes=this.engine.FS.readFile(path);}catch{continue;}
      if(bytes.length>131072||bytes.length===file.last.length&&bytes.every((v,i)=>v===file.last[i]))continue;
      file.last=new Uint8Array(bytes);post({type:'companion-file',path,sha256:file.sha256,text:new TextDecoder().decode(bytes)});
    }
  }
  readArrays(post){
    if(!this.document||this.failed)return;this.refreshArrays(this.document);
    for(const[id,array]of this.arrays){if(!array.pointer)continue;if(this.api.arrayRead(id,array.pointer,array.length)===0){const samples=this.engine.HEAPF32.slice(array.pointer>>2,(array.pointer>>2)+array.length);post({type:'array',key:String(id),samples},[samples.buffer]);}}
  }
}
