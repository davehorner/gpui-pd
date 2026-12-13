#!/usr/bin/env python3
"""Record manual control use or replay reviewed help recipes through the shared MCP bridge."""
import argparse
from datetime import datetime, timezone
import importlib.util
import json
from pathlib import Path
import time

ROOT = Path(__file__).resolve().parent.parent
spec = importlib.util.spec_from_file_location('mcp_test', Path(__file__).with_name('test-mcp.py'))
mcp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mcp)

def is_error(line):
    return line.startswith('error:') or 'connection failed' in line or "couldn't create" in line

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--url', required=True)
    p.add_argument('--workspace', default='help')
    p.add_argument('--id', required=True)
    p.add_argument('--platform', choices=['native', 'android', 'wasm'], default='native')
    mode = p.add_mutually_exclusive_group(required=True)
    mode.add_argument('--recipe', type=Path, help='Reviewed recipe; arbitrary message boxes are never clicked automatically')
    mode.add_argument('--record-seconds', type=float, help='Record manual control messages for this many seconds, then export replay steps')
    mode.add_argument('--discover', action='store_true', help='List controls and supported semantic actions without interacting')
    p.add_argument('--output', type=Path, required=True, help='Report destination; reports are not published automatically')
    args = p.parse_args()
    entries = json.loads((ROOT/'patches/help-metadata.json').read_text(encoding='utf-8'))['entries']
    entry = next(e for e in entries if e['id'] == args.id)
    recipe = json.loads(args.recipe.read_text(encoding='utf-8')) if args.recipe else None
    if recipe:
        assert recipe['id'] == args.id, 'Recipe targets a different patch'
        assert recipe['source_sha256'] == entry['source_sha256'], 'Source changed: review the recipe before replay'
        assert len(recipe['steps']) <= 1024, 'Recipe exceeds 1024 steps'
    if args.record_seconds is not None:
        assert 0 < args.record_seconds <= 3600
    client = mcp.Client(args.url)
    command = lambda action, argument='': client.command(args.workspace, action, argument)
    previous_ids=json.loads(command('current')).get('ids',[])
    command('example', args.id)
    deadline = time.monotonic()+15
    while command('title') != entry['filename'] or (previous_ids and json.loads(command('current')).get('ids')==previous_ids):
        assert time.monotonic() < deadline, 'Example did not open'
        time.sleep(.1)
    time.sleep(.5)  # Allow native/remote engine and GOP discovery to settle.
    discovered = json.loads(command('controls'))
    if args.discover:
        args.output.write_text(json.dumps({'id':args.id, 'source_sha256':entry['source_sha256'], 'controls':discovered}, indent=2)+'\n', encoding='utf-8')
        print(f'Discovered {len(discovered)} actionable candidates (including unsupported actions); no controls exercised.')
        return
    original_levels = json.loads(command('levels'))
    current_path = []
    def navigate(path):
        nonlocal current_path
        for _ in current_path:
            command('parent')
        current_path = []
        for index in path:
            command('enter', str(index))
            current_path.append(index)
    def signal():
        levels = json.loads(command('levels'))
        return max(levels[2:4]) > -80
    report = {'started_at':datetime.now(timezone.utc).isoformat(), 'id':args.id, 'source_sha256':entry['source_sha256'], 'platform':args.platform,
              'status':'not_tested', 'recipe_scope':recipe.get('scope') if recipe else None, 'scope':'Semantic control dispatch and observed console/output levels; not pointer hit-testing, audible-device or full help validation.',
              'controls_discovered':len(discovered), 'controls_exercised':0, 'steps_executed':0, 'steps':[]}
    try:
        command('volume', '0.15')
        command('mute', 'false')
        command('start')
        time.sleep(.25)
        report['sound_observed_before_interaction'] = signal()
        command('clear-console')
        command('clear-interactions')
        command('record-interactions', 'true')
        started = time.monotonic()
        if recipe:
            for step in recipe['steps']:
                assert 0 <= step.get('wait_ms',250) <= 10000
                navigate(step.get('path',[]))
                controls = json.loads(command('controls'))
                candidates = [c for c in controls if c['path']==current_path and c['index']==step.get('index')]
                if step.get('index') is None:
                    candidates = [c for c in controls if c['index'] is None and c['text']==step['text']]
                assert len(candidates)==1, f'Ambiguous or missing control: {step}'
                target = candidates[0]
                # Recorded text is diagnostic; source hash + path/index bind the exact original control.
                action = {key:value for key,value in step.items() if key in ('action','value','note','velocity')}
                action['id'] = target['id']
                command('interact', json.dumps(action))
                time.sleep(step.get('wait_ms',250)/1000)
                levels=json.loads(command('levels'))
                result={'target':target, 'request':action, 'levels':levels}
                if 'expect_sound' in step:
                    result['sound_check']=(max(levels[2:4]) > -80)==step['expect_sound']
                report['steps'].append(result)
        else:
            print('Recording manual control interactions now.', flush=True)
            while time.monotonic()-started < args.record_seconds:
                time.sleep(.1)
                report['steps'].append({'levels':json.loads(command('levels'))})
        command('record-interactions', 'false')
        recording = json.loads(command('interaction-log'))
        report['recording'] = recording
        report['editor_version'] = recording.get('editor_version')
        events = recording['events']
        report['controls_exercised'] = len({event['id'] for event in events})
        report['steps_executed'] = len(events)
        console = json.loads(command('console'))
        report['console'] = [line for line in console if line.strip()]
        report['console_message_count'] = len(report['console'])
        report['console_error_count'] = sum(is_error(line) for line in report['console'])
        report['console_may_be_truncated'] = len(console) >= 200
        report['sound_observed_after_interaction'] = bool(events) and any(max(step['levels'][2:4]) > -80 for step in report['steps'])
        if recipe:
            expected = recipe.get('expect',{})
            checks = {'no_dropped_events':recording['dropped']==0,
                      'console_complete':not report['console_may_be_truncated'],
                      'console_errors':report['console_error_count'] <= expected.get('max_console_errors',0),
                      'events_dispatched':len(events)>=len(recipe['steps']) and bool(events),
                      'step_expectations':all(step.get('sound_check',True) for step in report['steps'])}
            if 'sound' in expected:
                checks['sound'] = report['sound_observed_after_interaction']==expected['sound']
            report['checks'] = checks
            report['status'] = 'pass' if all(checks.values()) else 'fail'
        else:
            report['status'] = 'recorded'
            replay=[]
            unsupported=[]
            for event in events:
                step = {key:event[key] for key in ('path','index','text')}
                values=event['values']
                if event.get('runtime_owner') is not None or not event.get('actions'):
                    unsupported.append(event);continue
                if event['selector']=='bang' and 'bang' in event['actions']:step['action']='bang'
                elif event['selector']=='float' and len(values)==1 and 'value' in event['actions']:step.update(action='value',value=values[0])
                elif event['selector']=='list' and len(values)==2 and 'note' in event['actions']:step.update(action='note',note=values[0],velocity=values[1])
                else:unsupported.append(event);continue
                step['wait_ms']=250
                replay.append(step)
            report['recipe_to_review']={'id':args.id,'source_sha256':entry['source_sha256'],'steps':replay,'expect':{'max_console_errors':0}}
            report['unsupported_replay_events']=unsupported
    except Exception as error:
        report.update(status='fail',error=str(error))
        try:
            report['recording']=json.loads(command('interaction-log'))
            report['steps_executed']=len(report['recording']['events'])
            report['controls_exercised']=len({e['id'] for e in report['recording']['events']})
            report['console']=json.loads(command('console'))
        except Exception:
            pass
        raise
    finally:
        # Stop clocks/held notes by reloading the original patch; restore output settings.
        cleanup_errors=[]
        for action,argument in [('record-interactions','false'),('stop',''),('example',args.id)]:
            try:command(action,argument)
            except Exception as error:cleanup_errors.append(str(error))
        time.sleep(.5)
        for action,argument in [('stop',''),('mute',str(bool(original_levels[1])).lower()),('volume',str(original_levels[6]))]:
            try:command(action,argument)
            except Exception as error:cleanup_errors.append(str(error))
        if cleanup_errors:report.update(status='fail',cleanup_errors=cleanup_errors)
        report['finished_at']=datetime.now(timezone.utc).isoformat()
        args.output.write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    print(f"{report['status']}: {report['controls_exercised']} controls, {report['steps_executed']} events, {report['console_message_count']} console messages")
    if report['status']=='fail':raise SystemExit(1)

if __name__=='__main__':main()
