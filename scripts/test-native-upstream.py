"""Exercise the actual desktop/Android native editor, audio callback and monitor.
Desktop: set VISIBLE_DAVE_PD_TEST_DIR before launching a debug --pd build.
Android: debug APK's existing test intent dispatches these diagnostics.
"""
import argparse,json,subprocess,time,uuid
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--serial');p.add_argument('--directory',default='target/pd-audit');p.add_argument('--output',default='target/native-upstream-results.json');p.add_argument('--examples',help='Comma-separated catalog IDs');args=p.parse_args()
root=Path(args.directory);root.mkdir(parents=True,exist_ok=True)
examples=json.loads(Path('patches/library.json').read_text(encoding='utf-8'))
def adb(*parts):return subprocess.check_output(['adb','-s',args.serial,*parts],text=True,encoding='utf-8',errors='replace',stderr=subprocess.STDOUT,timeout=30)
def action(number):
    if args.serial:
        def records():
            return [(line,json.loads(line.split('PD_EDITOR_TEST ',1)[1])) for line in adb('logcat','-d','-s','BrainViewer:I','-v','threadtime').splitlines() if 'PD_EDITOR_TEST ' in line]
        previous=records();previous=previous[-1][0] if previous else None
        adb('shell','am','start','-n','org.visibledave.brain/.MainActivity','--ei','emidi-test',str(number))
        for _ in range(100):
            found=records()
            if found and found[-1][0]!=previous and found[-1][1]['action']==number:return found[-1][1]
            time.sleep(.1)
    else:
        token=uuid.uuid4().hex;part=root/'request.part';part.write_text(f'{token}:{number}',encoding='utf-8');part.replace(root/'request.txt')
        for _ in range(200):
            try:
                value=json.loads((root/'response.json').read_text())
                if value['token']==token:return value
            except (OSError,ValueError):pass
            time.sleep(.05)
    raise TimeoutError(f'Editor diagnostic {number} did not respond')
def sample(delay=.2):time.sleep(delay);return action(220)
def audible(v):return v['running'] and not v['muted'] and all(x>-85 for x in v['rms']) and v['monitorPd'] and v['monitorVisible']
selected=set(args.examples.split(',')) if args.examples else {e['id'] for e in examples}
assert selected<={e['id'] for e in examples},selected
results=[]
try:
    for i,example in enumerate(examples):
        if example['id'] not in selected:continue
        action(227);action(222);action(224);action(200+i)
        samples=[sample(.2) for _ in range(3)];before=next((v for v in samples if audible(v)),samples[-1]);assert audible(before),(example['id'],samples)
        assert before['id']==example['id'] and before['error'] is None,before
        action(223);action(228);low=sample();assert abs(low['volume']-.25)<.001 and audible(low),low
        action(221);muted=sample();assert muted['running'] and muted['muted'] and muted['rms']==[-100.,-100.] and muted['peak']==[-100.,-100.],muted
        action(224);changed=sample();assert changed['muted'] and abs(changed['volume']-.75)<.001 and changed['rms']==[-100.,-100.],changed
        action(222);action(228);restored=sample();assert audible(restored),restored
        action(226);hidden=sample();assert not hidden['running'] and hidden['monitorVisible'] and not hidden['pdMode'],hidden
        action(227);returned=sample();assert not returned['running'] and returned['monitorVisible'] and returned['pdMode'],returned
        # Selecting the same example retriggers audition after returning.
        action(200+i);resumed=sample(.3);assert audible(resumed),resumed
        result={'id':example['id'],'before':before,'low':low,'muted':muted,'volumeWhileMuted':changed,'restored':restored,'hidden':hidden,'returned':returned,'resumed':resumed};results.append(result)
        print('PASS',example['id'],'stereo meters, 25%/75% volume, mute/unmute, view changes and replay',flush=True)
finally:
    try:action(225)
    finally:Path(args.output).write_text(json.dumps({'platform':'android' if args.serial else 'desktop','examples':results},indent=2)+'\n',encoding='utf-8')
assert len(results)==len(selected)
