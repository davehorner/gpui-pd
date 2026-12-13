"""Audit every catalogued upstream help patch in an isolated native process."""
from pathlib import Path
from concurrent.futures import ThreadPoolExecutor
from collections import Counter
import argparse,json,subprocess
root=Path(__file__).resolve().parent.parent
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--engine',type=Path,default=root/'target/debug/examples/check-pd-library.exe')
parser.add_argument('--timeout',type=float,default=30)
parser.add_argument('--jobs',type=int,default=2)
parser.add_argument('--reuse-report',action='store_true',help='Regenerate catalog and summary from the existing audit')
parser.add_argument('--only',action='append',help='Recheck matching help filenames, retaining the other results')
args=parser.parse_args()
folder=root/'patches/extensions';catalog=json.loads((folder/'catalog.json').read_text())
examples=[e for entries in catalog.values() for e in entries]
def check(example):
    path=root/'patches'/example['path']
    source=path.read_text(encoding='utf8',errors='replace').splitlines()
    warnings=[f'Possible missing semicolon after object on line {i+1}' for i,line in enumerate(source[:-1]) if line.startswith('#X obj ') and not line.rstrip().endswith(';') and source[i+1].startswith(('#X ','#N ','#C ','#A '))]
    try:
        p=subprocess.run([str(args.engine.resolve()),str(path.resolve())],capture_output=True,timeout=args.timeout)
        lines=p.stdout.decode('utf8',errors='replace').splitlines()
        records=[line[len('PD_CHECK_RESULT:'):] for line in lines if line.startswith('PD_CHECK_RESULT:')]
        result=json.loads(records[-1]) if records else {'loaded':False,'error':f'Process exited without result ({p.returncode})'}
    except subprocess.TimeoutExpired:result={'loaded':False,'error':'Timed out'}
    except (ValueError,OSError) as error:result={'loaded':False,'error':str(error)}
    lines=result.get('prints','').splitlines()
    result['console_message_count']=sum(bool(line.strip()) for line in lines) if 'prints' in result else None
    result['console_error_count']=sum(line.startswith('error:') or 'connection failed' in line for line in lines) if 'prints' in result else None
    errors=sorted(set(line for line in lines if line.startswith('error:') or 'connection failed' in line))
    missing=sorted(set(lines[i-1].split(': ',1)[-1] for i,line in enumerate(lines) if "couldn't create" in line and i))
    result.pop('prints',None)
    result.update(id=example['id'],path=example['path'],errors=errors,missing_objects=missing,source_warnings=warnings)
    result['status']='Load checked' if result.get('loaded') and result.get('finite') and not errors else 'Needs work'
    return result
if args.reuse_report:results=json.loads((folder/'audit.json').read_text())
else:
    selected=[e for e in examples if not args.only or Path(e['path']).name in args.only]
    checked=[]
    with ThreadPoolExecutor(max_workers=args.jobs) as pool:
        for index,result in enumerate(pool.map(check,selected),1):
            checked.append(result)
            if index%50==0:print(f'Checked {index}/{len(selected)} help patches',flush=True)
    if args.only:
        previous={r['id']:r for r in json.loads((folder/'audit.json').read_text())};previous.update({r['id']:r for r in checked})
        results=[previous[e['id']] for e in examples]
    else:results=checked
for result in results:result.pop('syntax_repairs',None)
(folder/'audit.json').write_text(json.dumps(results,indent=2)+'\n')
by_id={r['id']:r for r in results}
for entries in catalog.values():
    for example in entries:
        r=by_id[example['id']];detail='; '.join(r['errors'][:2]) or r.get('error','')
        if r.get('source_warnings'):detail+='; '+r['source_warnings'][0]
        origin='Original upstream help.'
        example['description']=f"{origin} {r['status']} (native load/render/GOP audit; interactions not fully verified)."+(' '+detail if detail else '')
(folder/'catalog.json').write_text(json.dumps(catalog,indent=2)+'\n')
text=['# Upstream help compatibility audit','','Native load/render/GOP checks, not complete interactive or audio validation.','','Bundled help and companions match the pinned upstream bytes; no help-file edits are applied.','']
for library,entries in catalog.items():
    rows=[by_id[e['id']] for e in entries];ok=sum(r['status']=='Load checked' for r in rows)
    text+= [f'## {library.upper() if library=="else" else "Cyclone"}','','%d / %d help patches load/render without captured Pd errors.'%(ok,len(rows)),'','Most frequent missing object classes:','','| Object | Affected help patches |','| --- | ---: |']
    def missing_class(message):
        words=message.split()
        if words[0]=='clone':
            # Rank the unavailable abstraction, not Pd's working clone class.
            for word in words[1:]:
                if word.startswith(('else/','cyclone/')):return word
        return words[0]
    counts=Counter(name for row in rows for name in {missing_class(n) for n in row['missing_objects'] if n.split()})
    for name,count in sorted(counts.items(),key=lambda item:(-item[1],item[0]))[:30]:text.append(f'| `{name}` | {count} |')
    failures=[r for r in rows if not r.get('loaded')]
    text+=['','Load/check failures:','']+[f"- `{Path(r['path']).name}`: {r.get('error','Unknown')}"+(' ('+'; '.join(r['source_warnings'][:2])+')' if r.get('source_warnings') else '') for r in failures]+['']
    print(library,ok,'/',len(rows),'load checked;',len(failures),'load/check failures')
(root/'docs/extension-help-audit.md').write_text('\n'.join(text)+'\n')
# Refresh app-owned metadata, never the original upstream help files.
import sys
subprocess.run([sys.executable,str(root/'scripts/generate-help-metadata.py')],check=True)
