"""Record every Vanilla, ELSE and Cyclone help patch in isolated native processes."""
import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time

ROOT=Path(__file__).resolve().parent.parent

def main():
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--engine',type=Path,default=ROOT/'target/debug/examples/audit-help.exe')
    p.add_argument('--output',type=Path,default=ROOT/'target/released-help-tests/native')
    p.add_argument('--help-directory',type=Path,default=ROOT/'target/pd-help')
    p.add_argument('--seconds',type=int,default=3)
    p.add_argument('--jobs',type=int,default=8)
    p.add_argument('--timeout',type=float,default=25)
    p.add_argument('--only',action='append',help='Audit matching IDs only (smoke tests)')
    args=p.parse_args();assert 1<=args.seconds<=30 and 1<=args.jobs<=16
    engine=args.engine.resolve(strict=True);output=args.output.resolve();output.mkdir(parents=True,exist_ok=True)
    help_root=args.help_directory.resolve();entries=json.loads((help_root/'metadata.json').read_text(encoding='utf-8'))['entries']
    catalog={e['id']:e for e in json.loads((help_root/'manifest.json').read_text())['examples']}
    entries=[e for e in entries if not args.only or e['id'] in args.only]
    env=os.environ.copy();env.pop('GPUI_PD_HELP_METADATA_FILE',None)
    env['PATH']='C:\\Program Files\\gstreamer\\1.0\\msvc_x86_64\\bin;'+env.get('PATH','') if os.name=='nt' else env.get('PATH','')
    started=time.monotonic();results=[]
    def check(entry):
        path=help_root/'files'/catalog[entry['id']]['path']
        error=None;stdout=stderr=b'';code=None
        try:
            assert hashlib.sha256(path.read_bytes()).hexdigest()==entry['source_sha256'],'Source changed since metadata generation'
            proc=subprocess.Popen([str(engine),str(path.resolve()),entry['id'],entry['source_sha256'],str(output),str(args.seconds)],stdout=subprocess.PIPE,stderr=subprocess.PIPE,env=env,creationflags=subprocess.CREATE_NO_WINDOW if os.name=='nt' else 0)
            try:stdout,stderr=proc.communicate(timeout=args.timeout);code=proc.returncode
            except subprocess.TimeoutExpired:
                if os.name=='nt':subprocess.run(['taskkill','/PID',str(proc.pid),'/T','/F'],capture_output=True,creationflags=subprocess.CREATE_NO_WINDOW)
                else:proc.kill()
                stdout,stderr=proc.communicate();error=f'Process timed out after {args.timeout}s'
            records=[line.removeprefix('HELP_AUDIT_RESULT:') for line in stdout.decode('utf-8',errors='replace').splitlines() if line.startswith('HELP_AUDIT_RESULT:')]
            result=json.loads(records[-1]) if records else None
            if result and result.get('kind')=='help-audition':return result
            error=error or (result or {}).get('error') or f'Process exited without a result ({code})'
        except (OSError,ValueError,AssertionError) as exc:error=str(exc)
        lines=(stdout+stderr).decode('utf-8',errors='replace').splitlines()[-10000:]
        result={'kind':'help-audition','schema_version':1,'id':entry['id'],'source_sha256':entry['source_sha256'],'platform':'native','loaded':False,'completed':False,'status':'fail','load_error':error,'sound_behavior':'unknown','saved':True,'modified':False,'finished_at_ms':int(time.time()*1000),'selected_seconds':args.seconds,'elapsed_seconds':0,'audit_mode':'isolated_realtime','scope':'Isolated native help audit; process failed or timed out before completing its audio capture.','console':lines,'console_message_count':len(lines),'console_error_count':sum(line.startswith('error:') for line in lines),'console_dropped':0,'interactions':[]}
        file=output/(hashlib.sha256(entry['id'].encode()).hexdigest()[:24]+'.native.json')
        result['report_path']=str(file);file.write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8');return result
    journal=output/'progress.json'
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        jobs={pool.submit(check,e):e for e in entries}
        for future in as_completed(jobs):
            result=future.result();results.append(result)
            # Keep a compact, recoverable progress report while raw evidence stays per-patch.
            if len(results)%10==0 or len(results)==len(entries):
                counts=dict(Counter(r['status'] for r in results))
                journal.write_text(json.dumps({'completed':len(results),'total':len(entries),'elapsed_seconds':round(time.monotonic()-started,1),'status':counts,'last_id':result['id']},indent=2)+'\n',encoding='utf-8')
                print(f"{len(results)}/{len(entries)} {counts} ({time.monotonic()-started:.0f}s)",flush=True)
    for result in results:
        for key in ('console','interactions'):result.pop(key,None)
    report_file=output/'summary.json'
    if args.only and report_file.exists():
        previous={r['id']:r for r in json.loads(report_file.read_text(encoding='utf-8'))}
        previous.update({r['id']:r for r in results});results=sorted(previous.values(),key=lambda r:r['id'])
    report_file.write_text(json.dumps(results,indent=2)+'\n',encoding='utf-8')
    print('All selected released-ZIP patches recorded; source metadata and original assets unchanged.',flush=True)

if __name__=='__main__':main()
