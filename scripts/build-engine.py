"""Build a pinned official Pure Data checkout with Emscripten. No npm."""
from pathlib import Path
import argparse, json, os, re, shutil, subprocess, sys

root = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser()
parser.add_argument('--sdk', default=str(root / '.tools/emsdk'))
parser.add_argument('--debug', action='store_true', help='Keep function names and runtime assertions for engine diagnostics')
parser.add_argument('--else-keyboard', action='store_true', help='Include the reviewed ELSE keyboard GUI and note-state bridge')
parser.add_argument('--extensions',choices=['none','all'],default='none',help='Include the same reviewed ELSE/Cyclone sources as the native engine')
parser.add_argument('--output', type=Path, help='Build an isolated engine directory without replacing shared runtime assets')
parser.add_argument('--disable-threaded-recording','--disable-threaded-streaming',dest='disable_threaded_streaming',action='store_true',help='Reject writesf recording safely in a threadless browser prototype')
args = parser.parse_args()
if args.extensions=='all' and args.else_keyboard:parser.error('--else-keyboard is the minimal keyboard build; use --extensions all without it')
sdk = Path(args.sdk).resolve()
source = root / 'crates/pd-engine-sys/vendor/pure-data'
pin = (root / 'crates/pd-engine-sys/src/pure-data-revision.txt').read_text().strip()
revision = pin
makefile = (source / 'libpd/Makefile').read_text().replace('\\\n',' ')
def sources(variable):
    found = re.search(r'^' + variable + r' = (.*)$', makefile, re.M)
    return found.group(1).split()
files = [source/'src'/name for name in sources('PDSRC') + sources('LIBPDSRC')]
# The pinned source includes a correctly typed _inlet_wrong adapter, but its
# three typed-inlet registrations still pass the two-argument inlet_wrong
# function as a four-argument anything method. Native ABIs tolerate that;
# Wasm traps on invalid input. Use the existing adapter in a generated copy,
# keeping the official checkout unchanged and avoiding global cast emulation.
compat = root/'target/pd-wasm-compat'
compat.mkdir(parents=True,exist_ok=True)
inlets = (source/'src/m_obj.c').read_text()
for kind in ('pointer','float','symbol'):
    original = f'class_addanything({kind}inlet_class, inlet_wrong);'
    if inlets.count(original) != 1:
        raise SystemExit('Pinned Pd inlet registrations changed; review the WASM adapter')
    inlets = inlets.replace(original,f'class_addanything({kind}inlet_class, _inlet_wrong);')
(compat/'m_obj.c').write_text(inlets)
# A #N struct declaration is a message, not an object constructor. Its upstream
# implementation returns a pointer, but Pd dispatches this registration through
# a void A_GIMME method. Keep that ABI exact on WASM and discard the return value.
templates=(source/'src/g_template.c').read_text()
registration='class_addmethod(pd_canvasmaker, (t_method)template_usetemplate,'
assert templates.count(registration)==1
adapter='''static void gpui_template_usetemplate(void *dummy, t_symbol *s,
    int argc, t_atom *argv) { (void)template_usetemplate(dummy, s, argc, argv); }

'''
templates=templates.replace('static void template_setup(void)',adapter+'static void template_setup(void)').replace(registration,'class_addmethod(pd_canvasmaker, (t_method)gpui_template_usetemplate,')
(compat/'g_template.c').write_text(templates)
files=[compat/'g_template.c' if f.name=='g_template.c' else f for f in files]
traversal=(source/'src/g_traversal.c').read_text()
signature='static void elem_free(t_elem *x, t_gpointer *gp)'
assert traversal.count(signature)==1
# gp is unused; Pd free methods receive only their object pointer.
(compat/'g_traversal.c').write_text(traversal.replace(signature,'static void elem_free(t_elem *x)'))
files=[compat/'g_traversal.c' if f.name=='g_traversal.c' else f for f in files]
files = [compat/'m_obj.c' if f.name == 'm_obj.c' else f for f in files]
# The process-wide loader cache must not retain instance-owned symbol pointers.
loader=(source/'src/s_loader.c').read_text()
assert 't_symbol *ll_name;' in loader and 'if (ll->ll_name == s)' in loader
loader=loader.replace('t_symbol *ll_name;','char *ll_name;').replace('    t_symbol *s = gensym(classname);','').replace('if (ll->ll_name == s)','if (!strcmp(ll->ll_name, classname))').replace('ll->ll_name = gensym(classname);','ll->ll_name = (char *)getbytes(strlen(classname)+1);\n    if (!ll->ll_name) { freebytes(ll, sizeof(*ll)); return; }\n    strcpy(ll->ll_name, classname);')
(compat/'s_loader.c').write_text(loader)
files=[compat/'s_loader.c' if f.name=='s_loader.c' else f for f in files]
sound=(source/'src/d_soundfile.c').read_text(encoding='utf-8')
# A threadless WASM module cannot create Pd's streaming threads. Check startup
# failure and never wait for an absent thread during open/start/stop/destruction.
for prefix in ['readsf','writesf']:
    create=f'pthread_create(&x->x_childthread, 0, {prefix}_child_main, x);'
    assert sound.count(create)==1
    sound=sound.replace(create,f'if ({create[:-1]}) x->x_childthread = 0;')
    for method in ['open','start','stop','free']:
        pattern=r'(static void '+prefix+'_'+method+r'\([^)]*\)\s*\{)'
        if method=='free':
            guard='''if (!x->x_childthread) {
        pthread_cond_destroy(&x->x_requestcondition);
        pthread_cond_destroy(&x->x_answercondition);
        pthread_mutex_destroy(&x->x_mutex);
        freebytes(x->x_buf, x->x_bufsize); clock_free(x->x_clock); return;
    }'''
        elif method=='stop':guard='if (!x->x_childthread) { x->x_state = STATE_IDLE; return; }'
        else:guard=f'if (!x->x_childthread) {{ pd_error(x, "{prefix}~: streaming requires a threaded engine"); return; }}'
        sound,count=re.subn(pattern,lambda m:m[1]+'\n    '+guard,sound)
        assert count==1,(prefix,method)
if args.disable_threaded_streaming:
    def replace_body(text,name,body):
        match=re.search(r'static void '+name+r'\([^)]*\)\s*\{',text)
        assert match, name
        start=match.end();depth=1;end=start
        while depth:
            if text[end]=='{':depth+=1
            elif text[end]=='}':depth-=1
            end+=1
        return text[:start]+'\n'+body+'\n'+text[end-1:]
    sound=sound.replace('pthread_create(&x->x_childthread, 0, writesf_child_main, x);','x->x_childthread = 0; /* no streaming thread in this browser prototype */')
    for name in ['writesf_open','writesf_start']:
        sound=replace_body(sound,name,'    pd_error(x, "writesf~: recording is not enabled in this browser prototype");')
    sound=replace_body(sound,'writesf_stop','    x->x_state = STATE_IDLE;')
    sound=replace_body(sound,'writesf_free','    pthread_cond_destroy(&x->x_requestcondition);\n    pthread_cond_destroy(&x->x_answercondition);\n    pthread_mutex_destroy(&x->x_mutex);\n    freebytes(x->x_buf, x->x_bufsize);')
sound+='\n'+(root/'crates/pd-engine-sys/src/soundfile_decode.h').read_text(encoding='utf-8')
(compat/'d_soundfile.c').write_text(sound,encoding='utf-8')
files=[compat/'d_soundfile.c' if f.name=='d_soundfile.c' else f for f in files]
files.append(source/'extra/bob~/bob~.c')
files.append(source/'extra/lrshift~/lrshift~.c')
files.append(root/'crates/pd-engine-sys/src/pd_child.c')
stdout=(source/'extra/stdout/stdout.c').read_text()
stdout=stdout.replace('static void stdout_anything(t_stdout *x, t_symbol *s, int argc, t_atom *argv)\n{', 'extern int gpui_pd_child_stdout(t_symbol *,int,t_atom *);\nstatic void stdout_anything(t_stdout *x, t_symbol *s, int argc, t_atom *argv)\n{\n    if(gpui_pd_child_stdout(s,argc,argv))return;')
(compat/'stdout.c').write_text(stdout)
files.append(compat/'stdout.c')

output = args.output.resolve() if args.output else root / 'web/engine'
output.mkdir(parents=True,exist_ok=True)
extension_flags=[]
if args.extensions=='all':
    # A fresh destination makes Cargo rerun source generation even when CI
    # restores a build-script cache without our ignored export manifest.
    manifest_path=compat/f'extension-sources-{os.getpid()}.json'
    export_env=os.environ.copy();export_env['GPUI_PD_EXPORT_SOURCES']=str(manifest_path)
    subprocess.run(['cargo','check','--locked','-p','pd-engine-sys','--features','native,ext-else,ext-cyclone'],cwd=root,env=export_env,check=True)
    exported=json.loads(manifest_path.read_text(encoding='utf-8'))
    crate=root/'crates/pd-engine-sys';generated=Path(exported['c']['generated'])
    for name in exported['c']['files']:
        path=Path(name)
        if 'else-source' in path.parts and 'Shared' not in path.parts and any('else-source' in f.parts and 'Shared' not in f.parts and f.name==path.name for f in files):continue
        if any(part in ['else-source','cyclone-source'] for part in path.parts) or str(path).startswith(str(crate/'src/else')) or path==crate/'vendor/else/setup.c' or path==source/'extra/sigmund~/sigmund~.c':files.append(path)
        elif str(path).startswith(str(crate/'src/cyclone')) or path==crate/'src/gstreamer_media.c':files.append(path)
    files += [Path(name) for name in exported.get('cpp',{}).get('files',[])]
    includes=[crate/'src/else',crate/'src/cyclone',crate/'vendor/else/Source/Shared',crate/'vendor/cyclone/shared',generated/'plaits-source']
    includes += [generated/'else-source/Source/Shared',generated/'cyclone-source']
    extension_flags += ['-I'+str(path) for path in includes]
    (compat/'plaits-mode.h').write_text('#ifdef __cplusplus\n#define TEST 1\n#endif\n')
    extension_flags += ['-include',str(compat/'plaits-mode.h'),'-DGPUI_EXT_ELSE','-DGPUI_EXT_CYCLONE','-DCYCLONE_SINGLE_LIBRARY=0','-DSHARED_HIOFFSET=1','-DSHARED_LOWOFFSET=0','-D_USE_MATH_DEFINES','-Wno-incompatible-function-pointer-types']
    assets=compat/'extension-assets'
    for library,asset_source in [('else',generated/'else_assets.rs'),('cyclone',crate/'src/lib.rs')]:
        destination=assets/library;destination.mkdir(parents=True,exist_ok=True)
        for line in asset_source.read_text(encoding='utf-8').splitlines():
            if 'include_bytes!' not in line or not line.lstrip().startswith('("'):continue
            strings=re.findall(r'"(?:\\.|[^"\\])*"',line)
            name=json.loads(strings[0])
            if not name.endswith('.pd'):continue
            if 'concat!' in line:source_path=crate/json.loads(strings[-1]).lstrip('/')
            else:source_path=Path(json.loads(strings[-1]));source_path=source_path if source_path.is_absolute() else crate/'src'/source_path
            shutil.copyfile(source_path,destination/name)
    # The legacy external APIs register callbacks through Pd's erased method
    # pointers. Preserve native calling semantics across WASM's strict table ABI.
    extension_flags += ['--embed-file',str(assets)+'@/pd/runtime-extensions','-lc++','-lc++abi','-sEMULATE_FUNCTION_POINTER_CASTS=1','--profiling-funcs']
if args.else_keyboard:
    import hashlib
    vendor=root/'crates/pd-engine-sys/vendor/else'
    manifest=json.loads((vendor/'manifest.json').read_text(encoding='utf-8'))
    entry=next(e for e in manifest['files'] if e['path']=='Classes/Source/keyboard.c')
    data=(vendor/entry['path']).read_bytes()
    assert hashlib.sha256(data).hexdigest()==entry['sha256'], 'Unreviewed ELSE keyboard source'
    keyboard='#include "api.h"\n'+data.decode('utf-8')+'''\n
int gpui_else_keyboard_read(void *object,float *out,int count){t_keyboard *x=object;if(count!=128)return -1;for(int i=0;i<128;i++)out[i]=x->x_tgl_notes[i]!=0;return 0;}
void gpui_pd_keyboard_setup(void){keyboard_setup();class_addcreator((t_newmethod)keyboard_new,gensym("else/keyboard"),A_GIMME,0);}
'''
    (compat/'keyboard.c').write_text(keyboard,encoding='utf-8')
    files.append(compat/'keyboard.c')
env = os.environ.copy()
env['EM_CONFIG'] = str(sdk / '.emscripten')
env['EM_CACHE'] = str(sdk / 'upstream/emscripten/cache')
exports = ['gpui_pd_init','gpui_pd_open','gpui_pd_render','gpui_pd_dollarzero','libpd_bang','libpd_float','libpd_symbol',
           'libpd_start_message','libpd_add_float','libpd_add_symbol','libpd_finish_message','libpd_finish_list',
           'libpd_bind','libpd_unbind','libpd_read_array','libpd_write_array','libpd_arraysize','malloc','free']
exports += ['gpui_pd_begin','gpui_pd_end','gpui_pd_register','gpui_pd_create','gpui_pd_bridge','gpui_pd_remove',
            'gpui_pd_wire','gpui_pd_move','gpui_pd_rename_canvas','gpui_pd_canvas_message','gpui_pd_array_size',
            'gpui_pd_array_read','gpui_pd_array_write','gpui_pd_array_config','gpui_pd_object_address']
exports += ['gpui_pd_view_snapshot','gpui_pd_gop_reset','gpui_pd_gop_snapshot','gpui_pd_gop_values']
exports += ['gpui_pd_open_at','gpui_pd_music_level','libpd_add_to_search_path']
command = [sys.executable,str(sdk/'upstream/emscripten/emcc.py'),*[str(f) for f in files],str(root/'crates/pd-engine-sys/src/pd_bridge.c'),str(root/'crates/pd-engine-sys/src/pd_native_helpers.c'),str(root/'crates/pd-engine-sys/src/pd_editor.c'),
    '-I'+str(source/'src'),'-I'+str(source/'extra/stdout'),'-DPD','-DPD_INTERNAL','-DPDINSTANCE','-DUSEAPI_DUMMY','-DHAVE_UNISTD_H',
    '-DHAVE_ALLOCA_H','-DHAVE_ENDIAN_H','-DLIBPD_NO_NUMERIC','-O3','-flto','-Wno-int-conversion',
    '-sMODULARIZE=1','-sEXPORT_ES6=1','-sENVIRONMENT=web,worker','-sFILESYSTEM=1',
    '-sALLOW_MEMORY_GROWTH=1','-sINITIAL_MEMORY=33554432','-sMAXIMUM_MEMORY=268435456','-sSTACK_SIZE=8388608',
    '-sEXPORTED_FUNCTIONS='+json.dumps(['_'+e for e in exports]),
    '-sINCOMING_MODULE_JS_API='+json.dumps(['instantiateWasm','print','printErr']),
    '-sEXPORTED_RUNTIME_METHODS='+json.dumps(['cwrap','FS','UTF8ToString','HEAPF32','HEAPU8']),'-o',str(output/'pd-engine.js')]
command += extension_flags
if args.debug:
    command += ['--profiling-funcs','-sASSERTIONS=1','-sENVIRONMENT=web,worker,node']
if args.else_keyboard:
    command += ['-DGPUI_EXT_ELSE_KEYBOARD','-I'+str(root/'crates/pd-engine-sys/src/else')]
response=output/'engine-build.rsp'
response.write_text('\n'.join(json.dumps(str(arg)) for arg in command[2:]),encoding='utf-8')
subprocess.run(command[:2]+['@'+str(response)],env=env,check=True)
(output/'provenance.json').write_text(json.dumps({'repository':'https://github.com/pure-data/pure-data','revision':revision,'compiler':'Emscripten 7.0.4','optimization':'-O3 -flto','npm':False,'debug':args.debug,'compatibility':['m_obj.c: exact typed-inlet error adapter','g_template.c: void message adapter for saved struct declarations','g_traversal.c: one-argument element destructor','s_loader.c: own cached module names across instances','d_soundfile.c: guard failed streaming-thread startup and cleanup'],'limitations':['Streaming-file playback/recording requires a threaded engine']},indent=2))
print(f'Built upstream Pd {revision}: {(output/"pd-engine.wasm").stat().st_size:,} bytes')
if args.else_keyboard:
    info=json.loads((output/'provenance.json').read_text())
    info['extensions']=[{'name':'else/keyboard','source':entry['path'],'sha256':entry['sha256'],'license':entry['license']}]
    (output/'provenance.json').write_text(json.dumps(info,indent=2),encoding='utf-8')
if args.extensions=='all':
    import hashlib
    info=json.loads((output/'provenance.json').read_text())
    info['extensions']=[{'name':name,'manifest_sha256':hashlib.sha256((root/f'crates/pd-engine-sys/vendor/{name}/manifest.json').read_bytes()).hexdigest()} for name in ['else','cyclone']]
    info['extension_sources']='Shared native source adapters; reviewed permissive manifests. No GStreamer.'
    (output/'provenance.json').write_text(json.dumps(info,indent=2),encoding='utf-8')
if args.disable_threaded_streaming:
    info=json.loads((output/'provenance.json').read_text())
    info['limitations']=['writesf~ recording disabled; safe construction and cleanup in a threadless browser prototype']
    (output/'provenance.json').write_text(json.dumps(info,indent=2),encoding='utf-8')
if not args.output:
    runtime = root/'crates/pd-runtime/web/engine'
    runtime.mkdir(parents=True,exist_ok=True)
    for name in ['pd-engine.js','pd-engine.wasm','provenance.json']:
        shutil.copy2(output/name,runtime/name)
