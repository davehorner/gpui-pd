"""Observe native workers without editing their documents."""
import importlib.util,json,time
from pathlib import Path
root=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('m',root/'scripts/test-mcp.py');m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
c=m.Client('http://127.0.0.1:61692/mcp')
def cmd(a,b=''):return c.command('editor',a,b if isinstance(b,str) else json.dumps(b))
def read(a,b=''):return json.loads(cmd(a,b))
report_path=root/'target/iron-current-progress.json'
report=json.loads(report_path.read_text()) if report_path.exists() else dict(samples=[],speaking=[],moving_during_speech=[],max_workers=0)
last={}
for i in range(15):
    chat=read('assistant')['chat'];workers=chat.get('workers',[])
    report['max_workers']=max(report['max_workers'],sum(w['status']=='running' for w in workers))
    sample=dict(time=time.time(),status=chat['status'],workers=workers,documents={})
    for worker in workers:
        key=worker['document']
        try:
            speech=read('document-command',dict(document=key,action='speech',argument=''))
            pointer=read('document-command',dict(document=key,action='agent-pointer',argument='state'))
            point=pointer.get('pointer',{});point=point.get('screen') if isinstance(point,dict) else None
            if speech.get('speaking'):
                if key not in report['speaking']:report['speaking'].append(key)
                if last.get(key) and last[key]!=point and point and key not in report['moving_during_speech']:report['moving_during_speech'].append(key)
            last[key]=point
            sample['documents'][key]=dict(speaking=speech.get('speaking'),pointer=point)
        except Exception as e:sample['documents'][key]=dict(error=str(e))
    report['samples'].append(sample);report['chat']=chat
    report_path.write_text(json.dumps(report,indent=2),encoding='utf-8')
    if i==0 or not chat['running']:print(json.dumps({k:report[k] for k in ['max_workers','speaking','moving_during_speech']})+' '+chat['status']+' '+str(workers),flush=True)
    if not chat['running']:break
    time.sleep(2)
session=read('session')
report['session']=session
report['sources']={}
for doc in session['documents']:
    detail=read('session',dict(action='details',id=doc['id']))
    report['sources'][str(doc['key'])]=detail
    source=detail.get('source','')
    print(doc['key'],doc.get('title'), 'objects',source.count('#X obj'),'wires',source.count('#X connect'),'console',str(detail.get('console',''))[-350:],flush=True)
report_path.write_text(json.dumps(report,indent=2),encoding='utf-8')
