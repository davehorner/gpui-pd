"""Live assistant-tool regression across native, Android and WASM workspaces.

Uses disposable Voice test documents. Back up the native arrangement first.
Exercises real device speech and visible pointer/wire edits, without model calls.
"""
import argparse, concurrent.futures, json, time
from pathlib import Path
from importlib.machinery import SourceFileLoader

root = Path(__file__).parent
voices = SourceFileLoader('concurrent_voices', str(root/'test-document-voices.py')).load_module()
Client = voices.Client

def run(url, workspaces, output):
    def prepare(workspace):
        c = Client(url)
        fixture={'format':'gpui-pd-arrangement','version':1,'folders':[],'panes':[],
                 'active':0,'master_volume':.2,'master_muted':False,'layout':None}
        for key in range(2):
            fixture['panes'].append({'key':key,'tag':'concurrent-'+str(key),'selected':True,
                'gain':1,'muted':False,'running':False,'controls':[],
                'documents':[{'id':'voice-'+str(key),'name':'Voice test '+str(key)+'.pd',
                    'source':'#N canvas 0 0 600 400 12;\n#X obj 90 90 bng;\n#X text 90 150 Independent document;\n',
                    'dirty':False,'folder':None,'active':True}]})
        c.command(workspace,'arrangement',json.dumps({'action':'import','arrangement':fixture,'replace':True}))
        deadline=time.monotonic()+20
        while len(json.loads(c.command(workspace,'split-view'))['panes'])<2:
            if time.monotonic()>deadline:raise AssertionError((workspace,'Split layout did not become visible'))
            time.sleep(.1)
        keys = voices.exercise(url, workspace, create=False, leave=True)
        c.command(workspace, 'assistant', json.dumps({'action':'overlay'}))
        return workspace, keys
    with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
        prepared = list(pool.map(prepare, workspaces))
        lanes = [(w,k) for w,keys in prepared for k in keys]
        def local(lane, action, value=''):
            w,k = lane
            return Client(url).command(w, 'document-command', json.dumps({
                'document':k, 'action':action,
                'argument':value if isinstance(value,str) else json.dumps(value)}))
        def state(lane): return json.loads(local(lane, 'speech'))
        narration = ('This document is narrating independently while its oscillator and gain are created and connected with the blue pointer. '
                     'Other documents on desktop, Android, and the browser continue speaking and editing at the same time. ')*8
        try:
            list(pool.map(lambda lane:local(lane,'narrate',narration), lanes))
            deadline=time.monotonic()+40
            while time.monotonic()<deadline:
                speaking=list(pool.map(state,lanes))
                if all(v.get('phase')=='playing' for v in speaking):break
                assert not any(v.get('error') for v in speaking),speaking
                time.sleep(.1)
            else:raise AssertionError(('Not all six voices started',speaking))
            print('All six document voices are playing simultaneously.',flush=True)
            def edit(lane):
                assert state(lane)['speaking']
                local(lane,'agent-pointer',{'x':200,'y':90})
                oscillator=int(local(lane,'add',{'text':'osc~ 330','x':200,'y':90,'kind':'obj'}))
                local(lane,'agent-pointer',{'x':200,'y':180})
                gain=int(local(lane,'add',{'text':'*~ 0.02','x':200,'y':180,'kind':'obj'}))
                wire={'from':oscillator,'outlet':0,'to':gain,'inlet':0}
                local(lane,'agent-wire',wire)
                local(lane,'connect',wire)
                local(lane,'agent-wire','clear')
                local(lane,'agent-reference',{'objects':[oscillator,gain]})
                local(lane,'edit-object',{'index':oscillator,'text':'osc~ 440'})
                patch=json.loads(local(lane,'current'))
                assert patch['nodes'][oscillator]['text']=='osc~ 440',patch
                assert wire in patch['wires'],patch['wires']
                assert state(lane)['speaking'],'Editing interrupted narration'
                return {'workspace':lane[0],'document':lane[1],'objects_added':2,'connected':True,'edited_while_speaking':True}
            edits=list(pool.map(edit,lanes))
            # Stop one lane; every other platform/document must continue.
            local(lanes[0],'speech',{'action':'stop'})
            assert not state(lanes[0])['speaking']
            assert all(v['speaking'] for v in pool.map(state,lanes[1:]))
            for w,_ in prepared:Client(url).command(w,'assistant-stop')
            assert all(not v['speaking'] for v in pool.map(state,lanes))
            for lane in lanes:
                assert not json.loads(local(lane,'agent-pointer','state'))['active']
                assert not json.loads(local(lane,'agent-reference'))['objects']
            result={'passed':True,'simultaneous_voices':len(lanes),'edits':edits,
                    'speech':[{'workspace':w,'document':k,'backend':v.get('backend'),'voice':v.get('voice')} for (w,k),v in zip(lanes,speaking)],
                    'per_document_stop':True,'all_platform_stop':True,'model_calls':False}
            Path(output).write_text(json.dumps(result,indent=2))
            print(json.dumps(result),flush=True)
        finally:
            for w,_ in prepared:
                try:Client(url).command(w,'assistant-stop')
                except Exception:pass

if __name__=='__main__':
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument('--url',required=True);p.add_argument('--workspaces',nargs='+',default=['editor','remote/arrangement-phone','remote/concurrent-browser'])
    p.add_argument('--output',default='target/concurrent-platform-results.json')
    a=p.parse_args();run(a.url,a.workspaces,a.output)
