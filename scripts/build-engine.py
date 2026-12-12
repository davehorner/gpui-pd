"""Build a pinned official Pure Data checkout with Emscripten. No npm."""
from pathlib import Path
import argparse, json, os, re, shutil, subprocess, sys

root = Path(__file__).resolve().parent.parent
parser = argparse.ArgumentParser()
parser.add_argument('--sdk', default=str(root / '.tools/emsdk'))
parser.add_argument('--debug', action='store_true', help='Keep function names and runtime assertions for engine diagnostics')
args = parser.parse_args()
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
files = [compat/'m_obj.c' if f.name == 'm_obj.c' else f for f in files]
files.append(source/'extra/bob~/bob~.c')
files.append(source/'extra/lrshift~/lrshift~.c')
output = root / 'web/engine'
output.mkdir(parents=True,exist_ok=True)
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
command = [sys.executable,str(sdk/'upstream/emscripten/emcc.py'),*[str(f) for f in files],str(root/'crates/pd-engine-sys/src/pd_bridge.c'),str(root/'crates/pd-engine-sys/src/pd_editor.c'),
    '-I'+str(source/'src'),'-DPD','-DPD_INTERNAL','-DPDINSTANCE','-DUSEAPI_DUMMY','-DHAVE_UNISTD_H',
    '-DHAVE_ALLOCA_H','-DHAVE_ENDIAN_H','-DLIBPD_NO_NUMERIC','-O3','-flto','-Wno-int-conversion',
    '-sMODULARIZE=1','-sEXPORT_ES6=1','-sENVIRONMENT=web,worker','-sFILESYSTEM=1',
    '-sALLOW_MEMORY_GROWTH=1','-sINITIAL_MEMORY=33554432','-sMAXIMUM_MEMORY=268435456','-sSTACK_SIZE=8388608',
    '-sEXPORTED_FUNCTIONS='+json.dumps(['_'+e for e in exports]),
    '-sINCOMING_MODULE_JS_API='+json.dumps(['instantiateWasm','print','printErr']),
    '-sEXPORTED_RUNTIME_METHODS='+json.dumps(['cwrap','FS','UTF8ToString','HEAPF32','HEAPU8']),'-o',str(output/'pd-engine.js')]
if args.debug:
    command += ['--profiling-funcs','-sASSERTIONS=1','-sENVIRONMENT=web,worker,node']
subprocess.run(command,env=env,check=True)
(output/'provenance.json').write_text(json.dumps({'repository':'https://github.com/pure-data/pure-data','revision':revision,'compiler':'Emscripten 7.0.4','optimization':'-O3 -flto','npm':False,'debug':args.debug,'compatibility':['m_obj.c: register existing _inlet_wrong adapter for typed inlet errors']},indent=2))
print(f'Built upstream Pd {revision}: {(output/"pd-engine.wasm").stat().st_size:,} bytes')
runtime = root/'crates/pd-runtime/web/engine'
runtime.mkdir(parents=True,exist_ok=True)
for name in ['pd-engine.js','pd-engine.wasm','provenance.json']:
    shutil.copy2(output/name,runtime/name)
