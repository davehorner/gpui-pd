"""Live native shared audio/transport regression. Replaces a disposable editor's documents."""
import argparse
import importlib.util
import json
import math
from pathlib import Path
import time

spec=importlib.util.spec_from_file_location('routing_mcp',Path(__file__).with_name('test-mcp.py'))
mcp=importlib.util.module_from_spec(spec);spec.loader.exec_module(mcp)

def run(url):
    client=mcp.Client(url)
    def cmd(action,value=''):
        return client.command('editor',action,value if isinstance(value,str) else json.dumps(value))
    def read(action,value=''):return json.loads(cmd(action,value))
    def local(key,action,value=''):
        return cmd('document-command',dict(document=key,action=action,argument=value if isinstance(value,str) else json.dumps(value)))
    def wait(check,message):
        deadline=time.monotonic()+8
        while time.monotonic()<deadline:
            if check():return
            time.sleep(.1)
        raise AssertionError(message)
    def control(control,key=None,value=None):
        request=dict(action='control',control=control)
        if key is not None:request['key']=key
        if value is not None:request['value']=value
        return read('session',request)
    def source(key):
        return f'''#N canvas 0 0 560 420 12;
#X obj 20 20 bng 20 250 50 0 empty empty START 25 10 0 12 #ffffff #000000 #000000;
#X msg 20 70 1;
#X obj 200 20 sig~ {0.1*(key+1)};
#X obj 200 100 *~ 0;
#X obj 200 160 dac~;
#X obj 20 220 r {'gpui-session-play' if key==0 else 'unused-play'};
#X obj 20 270 r gpui-session-stop;
#X msg 160 270 0;
#X obj 20 330 print routing-start-{key};
#X obj 260 330 print routing-stop-{key};
#X connect 0 0 1 0;
#X connect 1 0 3 1;
#X connect 2 0 3 0;
#X connect 3 0 4 0;
#X connect 3 0 4 1;
#X connect 5 0 0 0;
#X connect 6 0 7 0;
#X connect 7 0 3 1;
#X connect 0 0 8 0;
#X connect 6 0 9 0;
'''
    arrangement=dict(format='gpui-pd-arrangement',version=1,folders=[],panes=[],active=0,master_volume=.2,master_muted=False,layout=None)
    for key in range(2):
        arrangement['panes'].append(dict(key=key,tag=f'routing-{key}',selected=True,gain=1,muted=False,running=False,controls=[],documents=[dict(id=f'routing-{key}',name=f'Routing {key}.pd',source=source(key),dirty=False,folder=None,active=True)]))
    cmd('arrangement',dict(action='import',arrangement=arrangement,replace=True))
    wait(lambda:any(d['key']==9000000 for d in read('session')['documents']),'Session did not appear')
    wait(lambda:not read('session')['restoring'],'Arrangement restoration did not finish')
    scratch=local(9000001,'source')
    assert 'inlet~' in scratch and 'outlet~' in scratch and 'adc~' in scratch
    def master():return read('session')['master_levels']
    cmd('session',dict(action='activate',id='assistant-session'));time.sleep(.2)
    def route_widgets_ready():
        controls=json.loads(local(9000000,'controls'))
        routes=read('session',dict(action='routing'))['routes']
        return all(any(f"gpui-session-{r['document']}-route" in v.get('text','') and v.get('value')==int(r['target']=='scratch') for v in controls) for r in routes)
    wait(route_widgets_ready,'Session route switches disagree with actual connections')
    try:
        control('start')
        for key in range(2):
            wait(lambda key=key:f'routing-start-{key}: bang' in local(key,'console'),f'Play did not trigger document {key}')
        wait(lambda:master()[2]>-35,'Shared mix did not reach Session output')
        audible=master()
        routes=read('session',dict(action='routing'))['routes']
        assert len({tuple(r['channels']) for r in routes})==2,routes
        cmd('session',dict(action='activate',id='doc:9000001:1'));time.sleep(.2)
        current=json.loads(local(9000001,'current'))
        child=next(i for i,n in enumerate(current['nodes']) if n['text']=='pd session-insert-1')
        local(9000001,'enter',str(child))
        left=int(local(9000001,'add',dict(kind='obj',text='*~ 0',x=20,y=110)))
        right=int(local(9000001,'add',dict(kind='obj',text='*~ 0',x=200,y=110)))
        local(9000001,'disconnect','1');local(9000001,'disconnect','0')
        for a,b in [(0,left),(left,2),(1,right),(right,3)]:local(9000001,'connect',dict(**{'from':a},outlet=0,to=b,inlet=0))
        local(9000001,'parent')
        wait(lambda:abs(master()[2]-20*math.log10(.02))<.5,'Bass effect changed other parts or did not isolate Bass')
        local(1,'audio-route',dict(action='connect',to='session'))
        wait(lambda:abs(master()[2]-20*math.log10(.06))<.5,'Direct Bass connection did not bypass its Scratch effect')
        try:local(1,'audio-route',dict(action='connect',document=0,to='session'))
        except RuntimeError:pass
        else:raise AssertionError('Document escaped its own routing scope')
        control('mute',9000001,1)
        wait(lambda:abs(master()[2]-20*math.log10(.04))<.5,'Scratch mute affected the direct Bass route')
        control('mute',9000001,0)
        wait(lambda:master()[2]>-35,'Scratch route did not resume')
        snapshot=read('arrangement');saved_routes=snapshot['audio_routes']
        assert next(r for r in saved_routes if r['document']==1)['target']=='session'
        cmd('arrangement',dict(action='import',arrangement=snapshot,replace=True))
        wait(lambda:not read('session')['restoring'],'Route round-trip did not restore')
        restored_routes=read('session',dict(action='routing'))['routes']
        assert restored_routes==saved_routes,(saved_routes,restored_routes)
        control('start')
        wait(lambda:abs(master()[2]-20*math.log10(.06))<.5,'Saved direct route or isolated effects did not restore')
        control('mute',value=1)
        wait(lambda:master()[2]<-90,'Master mute did not silence output')
        control('mute',value=0)
        control('stop')
        for key in range(2):
            wait(lambda key=key:f'routing-stop-{key}: bang' in local(key,'console'),f'Stop did not reach document {key}')
        control('start')
        wait(lambda:master()[2]>-35,'Session Play did not restart sequencers after Stop')
        for key in range(2):
            console=local(key,'console')
            assert 'nonsignal inlet' not in console and "couldn't create" not in console,console
        print(json.dumps(dict(passed=True,documents=2,transport=['explicit receiver','labelled START'],audible_levels=audible,scratch_insert=True,isolated_part_effects=True,direct_bypass=True,persisted_routes=True)))
    finally:
        control('mute',value=0);control('mute',9000001,0);control('stop')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__);parser.add_argument('--url',required=True);run(parser.parse_args().url)
