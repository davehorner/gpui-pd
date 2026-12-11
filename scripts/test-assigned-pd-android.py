"""Physical Android assigned-Pd test; --shared requires an existing joined host.

Uses only the debug APK's diagnostic intent API, never screen input.
The fixture needs its nested sibling abstraction and binary WAV to make sound.
"""
import argparse,json,subprocess,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--serial',required=True);p.add_argument('--shared',action='store_true');p.add_argument('--output',default='target/assigned-pd-android.json');args=p.parse_args()
adb=['adb','-s',args.serial];records=[]
def run(*command):return subprocess.check_output([*adb,*command],text=True,encoding='utf-8',errors='replace',timeout=25)
def action(number):
    def read():
        return [json.loads(line.split('EMIDI_ANDROID_TEST ',1)[1]) for line in run('logcat','-d','-s','BrainViewer:I','-v','brief').splitlines() if 'EMIDI_ANDROID_TEST ' in line]
    before=len(read());run('shell','am','start','-n','org.visibledave.brain/.MainActivity','--ei','emidi-test',str(number))
    deadline=time.monotonic()+10
    while time.monotonic()<deadline:
        found=read()[before:]
        for record in found:
            if record['action']==number:records.append(record);return record
        time.sleep(.1)
    raise RuntimeError('No diagnostic response '+str(number))
def samples(count=5):
    result=[]
    for _ in range(count):time.sleep(.37);result.append(action(20))
    return result
try:
    action(31 if args.shared else 30);time.sleep(3)
    playing=samples()
    assert all(s['playing'] for s in playing),playing
    assert all(max(s['rms'][c] for s in playing)>-65 for c in range(2)),playing
    assert playing[-1]['position']>playing[0]['position']+.8,playing
    if args.shared:
        assert all(s['networkActive'] and s['sequence']>0 and not s['catchingUp'] for s in playing),playing
        assert all(s['selected']>=1024 and abs(s['driftMs'] or 0)<50 for s in playing),playing
    action(21);muted=samples(3)
    assert all(s['muted'] and s['rms']==[-100.,-100.] and s['peak']==[-100.,-100.] for s in muted),muted
    assert muted[-1]['position']>playing[-1]['position'],muted
    action(22);unmuted=samples()
    assert all(max(s['rms'][c] for s in unmuted)>-65 for c in range(2)),unmuted
    if args.shared:
        action(4);time.sleep(3);paused=samples(3)
        assert all(not s['playing'] for s in paused),paused
        assert abs(paused[-1]['position']-paused[0]['position'])<.01,paused
        action(3);time.sleep(3);resumed=samples()
        assert all(s['playing'] and s['sequence']>paused[-1]['sequence'] for s in resumed),resumed
        assert all(max(s['rms'][c] for s in resumed)>-65 for c in range(2)),resumed
        assert all(abs(s['driftMs'] or 0)<50 for s in resumed),resumed
        sequence=resumed[-1]['sequence'];action(5);time.sleep(1);action(2)
        deadline=time.monotonic()+35
        while time.monotonic()<deadline:
            time.sleep(.5);joined=action(20)
            if joined['playing'] and joined['sequence']==sequence and not joined['catchingUp']:break
        else:raise AssertionError('Late join never caught up: '+str(joined))
        late=samples(6)
        assert all(s['playing'] and s['sequence']==sequence and not s['catchingUp'] for s in late),late
        assert all(max(s['rms'][c] for s in late)>-65 for c in range(2)),late
        assert all(abs(s['driftMs'] or 0)<50 for s in late),late
    print('PASS physical Android assigned Pd: nested abstraction + WAV, stereo output, mute/unmute, '+('shared restart, pause/resume, late join and <50 ms reported drift' if args.shared else 'local playback'))
finally:
    Path(args.output).write_text(json.dumps({'serial':args.serial,'shared':args.shared,'records':records},indent=2)+'\n')
