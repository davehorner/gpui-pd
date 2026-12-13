"""Live filtered Help sequencing, loading, pause/resume and cancellation regression."""
import argparse
import importlib.util
import json
from pathlib import Path
import time

spec=importlib.util.spec_from_file_location('mcp_test',Path(__file__).with_name('test-mcp.py'))
mcp=importlib.util.module_from_spec(spec);spec.loader.exec_module(mcp)

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);p.add_argument('--workspace',default='help');args=p.parse_args()
    client=mcp.Client(args.url)
    command=lambda action,argument='':client.command(args.workspace,action,argument)
    help=lambda action='state',**values:json.loads(command('help',json.dumps({'action':action,**values})))
    def wait(predicate,timeout=8):
        deadline=time.monotonic()+timeout
        while True:
            state=help();assert not state['error'],state
            if predicate(state):return state
            assert time.monotonic()<deadline,state
            time.sleep(.05)
    try:
        state=help('filter',library='Vanilla',query='osc~')
        results=state['results'];assert len(results)>=3
        assert all(i['id'].startswith('pd-help-') for i in results)
        help('duration',seconds=5)
        help('open',id=results[1]['id'])
        wait(lambda s:not s['loading'] and s['index']==1)
        state=help('pause');elapsed=state['elapsed']
        time.sleep(.3)
        assert help()['elapsed']==elapsed
        assert json.loads(command('levels'))[0]==0
        help('previous');wait(lambda s:not s['loading'] and s['index']==0)
        assert not help()['playing'];assert json.loads(command('levels'))[0]==0
        help('next');wait(lambda s:not s['loading'] and s['index']==1)
        help('duration',seconds=1);help('play')
        state=wait(lambda s:s['index']==2 and not s['loading'])
        assert state['queue']==results
        help('back');current=command('title');time.sleep(1.2)
        state=help();assert state['catalog'] and not state['active'] and not state['playing']
        assert command('title')==current and json.loads(command('levels'))[0]==0
        assert state['results']==results
        help('open',id=results[-1]['id'])
        state=wait(lambda s:s['completed'])
        assert not state['playing'] and state['index']==len(results)-1
        assert json.loads(command('levels'))[0]==0
        # A replacement load already queued when Back is pressed must not start audio later.
        help('open',id=results[0]['id']);help('back');time.sleep(.6)
        assert help()['catalog'] and json.loads(command('levels'))[0]==0
        try:help('duration',seconds=0)
        except RuntimeError:pass
        else:raise AssertionError('Invalid duration accepted')
        print(f'PASS {len(results)} filtered results: order, previous/next, pause/resume, timer, end, Back cancellation and DSP state')
    finally:
        help('back');help('duration',seconds=15)

if __name__=='__main__':main()
