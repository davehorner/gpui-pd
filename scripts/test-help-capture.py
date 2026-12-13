"""Verify automatic audio/console persistence and live sound classification."""
import argparse
import importlib.util
import json
from pathlib import Path
import time
import wave

spec=importlib.util.spec_from_file_location('mcp_test',Path(__file__).with_name('test-mcp.py'))
mcp=importlib.util.module_from_spec(spec);spec.loader.exec_module(mcp)
ROOT=Path(__file__).resolve().parent.parent

def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);p.add_argument('--workspace',default='help');args=p.parse_args()
    client=mcp.Client(args.url)
    help=lambda action='state',**kw:json.loads(client.command(args.workspace,'help',json.dumps({'action':action,**kw})))
    try:
        help('back');help('filter',library='All',query='',sound='all',audition='all',status='all',controls='all',console='all',interaction='all',platform='native',files='all')
        for id,expected in [('pd-help-osc~-help.pd','on_load'),('pd-help-bang~-help.pd','no_sound_observed'),('else-help-batch.rec~-help.pd','no_sound_observed')]:
            help('duration',seconds=1);help('open',id=id)
            deadline=time.monotonic()+10
            while True:
                state=help();result=state.get('last_result')
                if result and result['id']==id and result.get('completed'):break
                assert time.monotonic()<deadline,state
                time.sleep(.05)
            assert result['saved'],result
            assert result['sound_behavior']==expected,result
            assert result['audio']['frames']>0,result
            if id.startswith('else-'):
                assert result['status']=='fail' and result['console_error_count']>0,result
            with wave.open(result['audio']['path'],'rb') as wav:
                assert wav.getnchannels()==2 and wav.getnframes()>0 and wav.getsampwidth()==2
            help('back')
            entries=json.loads((ROOT/'patches/help-metadata.json').read_text(encoding='utf-8'))['entries']
            entry=next(e for e in entries if e['id']==id)
            assert entry['sound_behavior']==expected,entry
            assert entry['audition_tests']['native']['console_message_count']==result['console_message_count']
            print(f"PASS {id}: {expected}, {result['audio']['frames']} frames, {result['console_message_count']} console messages, WAV and metadata saved")
        help('duration',seconds=2);help('open',id='pd-help-tabplay~-help.pd')
        deadline=time.monotonic()+8
        while help()['loading']:
            assert time.monotonic()<deadline
            time.sleep(.05)
        time.sleep(.2)
        controls=json.loads(client.command(args.workspace,'controls'))
        trigger=next(c for c in controls if c['path']==[] and c['kind']=='msg' and c['text']=='0 48000')
        client.command(args.workspace,'interact',json.dumps({'id':trigger['id'],'action':'bang'}))
        while True:
            result=help().get('last_result')
            if result and result['id']=='pd-help-tabplay~-help.pd' and result.get('completed'):break
            assert time.monotonic()<deadline
            time.sleep(.05)
        assert result['sound_behavior']=='after_interaction',result
        help('back')
        print('PASS companion audio playback is classified after_interaction following a recorded control bang')
        state=help('filter',sound='no_sound_observed')
        assert any(e['id']=='pd-help-bang~-help.pd' for e in state['results'])
        assert all(e['id']!='pd-help-osc~-help.pd' for e in state['results'])
        print('PASS live sound filter updates without regenerating or rebuilding the app')
    finally:
        help('back');help('filter',sound='all');help('duration',seconds=15)

if __name__=='__main__':main()
