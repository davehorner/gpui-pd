"""Exercise the installed debug APK through its existing e_midi test intent API.

Uses physical-device CPAL output meters and transport positions, not mocked DSP.
The Java entry point rejects test intents in non-debuggable APKs.
"""
import argparse,json,subprocess,time
from pathlib import Path

parser=argparse.ArgumentParser()
parser.add_argument('--serial',required=True)
parser.add_argument('--output',default='target/android-pd-results.json')
parser.add_argument('--assign',action='store_true',help='Use AssignedSong + Player.assign instead of catalog selection')
args=parser.parse_args()
adb=['adb','-s',args.serial]
def run(*command):
    return subprocess.check_output([*adb,*command],text=True,encoding='utf-8',errors='replace',timeout=25)
def action(number):
    def records():
        result=[]
        for line in run('logcat','-d','-s','BrainViewer:I','-v','threadtime').splitlines():
            if 'EMIDI_ANDROID_TEST ' in line:
                record=json.loads(line.split('EMIDI_ANDROID_TEST ',1)[1])
                if record['action']==number:result.append((line,record))
        return result
    existing=records();previous=existing[-1][0] if existing else None
    run('shell','am','start','-n','org.visibledave.brain/.MainActivity','--ei','emidi-test',str(number))
    deadline=time.monotonic()+10
    while time.monotonic()<deadline:
        found=records()
        if found and found[-1][0]!=previous:return found[-1][1]
        time.sleep(.1)
    raise RuntimeError('No Android test response for action '+str(number))
manifest=json.loads(Path('vendor/1-visible-dave/vendor/e-midi/e_midi/puredata/manifest.json').read_text())
results=[]
try:
    for offset,song in enumerate(manifest['songs']):
        index=15+offset
        action(300+offset if args.assign else 100+index)
        # A newly opened audio device may need a few callbacks to start.
        samples=[]
        for _ in range(3):time.sleep(.5);samples.append(action(20))
        before=samples[-1]
        assert before['catalogSize']==15+len(manifest['songs']),before
        if args.assign:assert song['patch'] in before['status'],before
        else:assert before['selected']==index,before
        assert before['playing'] and not before['muted'],before
        assert all(max(s['rms'][c] for s in samples)>-70 for c in range(2)),samples
        assert all(max(s['peak'][c] for s in samples)>-70 for c in range(2)),samples
        action(21);time.sleep(.6);muted=action(20)
        assert muted['muted'] and muted['playing'],muted
        assert muted['rms']==[-100.,-100.] and muted['peak']==[-100.,-100.],muted
        assert muted['position']>before['position']+.4,(before,muted)
        action(22);time.sleep(.7);unmuted=action(20)
        assert not unmuted['muted'] and unmuted['playing'],unmuted
        assert all(v>-70 for v in unmuted['rms']),unmuted
        assert unmuted['position']>muted['position']+.5,(muted,unmuted)
        result={'id':song['id'],'title':song['title'],'before':before,'muted':muted,'unmuted':unmuted}
        results.append(result)
        print('PASS',song['id'],'assignment' if args.assign else 'selection','physical Android stereo RMS/peak, mute/unmute, continuous e_midi transport',flush=True)
finally:
    action(5)
    destination=Path(args.output);destination.parent.mkdir(parents=True,exist_ok=True)
    destination.write_text(json.dumps({'serial':args.serial,'assignment':args.assign,'songs':results},indent=2)+'\n')
assert len(results)==len(manifest['songs'])
