"""Build the pinned permissive browser PCM synthesizer; no npm or runtime network service."""
from pathlib import Path
import hashlib,json,os,re,subprocess,sys
root=Path(__file__).resolve().parent.parent;vendor=root/'vendor/flite';sdk=root/'.tools/emsdk';output=root/'web/flite-speech.js'
folders=['src/'+s for s in ['audio','utils','regex','hrg','stats','speech','lexicon','synth','wavesynth','cg']]+['lang/'+s for s in ['usenglish','cmulex','cmu_us_kal','cmu_us_kal16']]
files=[]
for folder in folders:
 text=(vendor/folder/'Makefile').read_text().replace('\\\n',' ')
 if folder=='src/audio':names=['auclient.c','auserver.c','audio.c','au_streaming.c','au_none.c']
 else:names=re.search(r'^SRCS\s*=\s*(.*)$',text,re.M).group(1).split()
 if folder=='src/utils':names+=['cst_file_stdio.c','cst_mmap_none.c']
 files += [vendor/folder/name for name in names]
assert all(p.is_file() for p in files)
inputs=files+list(vendor.rglob('*.h'))+[root/'scripts/pd-speech.c',Path(__file__)]
digest=hashlib.sha256(b''.join(p.read_bytes() for p in inputs)).hexdigest();stamp=root/'target/speech-build.sha256';stamp.parent.mkdir(exist_ok=True)
if output.is_file() and stamp.is_file() and stamp.read_text()==digest: print('Browser speech is current');sys.exit(0)
env=os.environ.copy();env['EM_CONFIG']=str(sdk/'.emscripten');env['EM_CACHE']=str(sdk/'upstream/emscripten/cache')
command=[sys.executable,str(sdk/'upstream/emscripten/emcc.py'),*[str(p) for p in files],str(root/'scripts/pd-speech.c'),'-I'+str(vendor/'include'),'-I'+str(vendor/'lang/usenglish'),'-I'+str(vendor/'lang/cmulex'),'-DCST_NO_SOCKETS','-O3','-flto','-sMODULARIZE=1','-sEXPORT_ES6=1','-sSINGLE_FILE=1','-sENVIRONMENT=worker','-sALLOW_MEMORY_GROWTH=1','-sSTACK_SIZE=2097152','-sEXPORTED_FUNCTIONS='+json.dumps(['_pd_tts_synthesize','_pd_tts_samples','_pd_tts_rate','_pd_tts_free','_malloc','_free']),'-sEXPORTED_RUNTIME_METHODS='+json.dumps(['ccall','HEAP16']),'-o',str(output)]
rsp=root/'target/speech-build.rsp';rsp.write_text('\n'.join(json.dumps(x) for x in command[2:]));subprocess.run(command[:2]+['@'+str(rsp)],env=env,check=True);stamp.write_text(digest)
print(f'Browser speech: {output.stat().st_size:,} bytes')
