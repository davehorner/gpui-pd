"""Exercise the original bassdrum help's trigger through the live editor."""
import argparse,importlib.util,json,time
from pathlib import Path
spec=importlib.util.spec_from_file_location('mcp',Path(__file__).with_name('test-mcp.py'))
mcp=importlib.util.module_from_spec(spec);spec.loader.exec_module(mcp)
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);args=p.parse_args()
c=mcp.Client(args.url);command=lambda action,arg='':c.command('help',action,arg)
help=lambda action='state',**kw:json.loads(command('help',json.dumps({'action':action,**kw})))
help('back');help('filter',library='All',query='',sound='all',status='all',controls='all',console='all',interaction='all',audition='all',files='all');help('duration',seconds=3)
help('open',id='else-help-bassdrum~-help.pd');deadline=time.monotonic()+10
while help()['loading']:
    assert time.monotonic()<deadline
    time.sleep(.05)
time.sleep(.15)
patch=json.loads(command('current'));controls=json.loads(command('controls'))
trigger=next(control for control in controls if control['path']==[] and control['text']=='1' and any(w['from']==control['index'] and patch['nodes'][w['to']]['text'].startswith(('else/float2imp~','else/bassdrum~')) for w in patch['wires']))
command('interact',json.dumps({'id':trigger['id'],'action':'bang'}))
heard=False
while True:
    levels=json.loads(command('levels'));heard|=max(levels[2:6])>-80
    result=help().get('last_result')
    if result and result['id']=='else-help-bassdrum~-help.pd' and result.get('completed'):break
    assert time.monotonic()<deadline
    time.sleep(.05)
assert heard and result['sound_behavior']=='after_interaction',result
assert result['console_error_count']==0 and result['saved'],result
print('PASS original bassdrum help: trigger -> stereo audio, no console errors, after_interaction evidence saved')
help('back');help('duration',seconds=15)
