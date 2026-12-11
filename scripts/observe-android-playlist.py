"""Observe real device transport while exercising playlist controls through the UI."""
import argparse,json,subprocess,time
from pathlib import Path
p=argparse.ArgumentParser();p.add_argument('--serial',required=True);p.add_argument('--seconds',type=float,default=25);p.add_argument('--output',required=True);a=p.parse_args()
adb=['adb','-s',a.serial]
def run(*args):return subprocess.check_output([*adb,*args],text=True,encoding='utf-8',errors='replace',timeout=15)
records=[];end=time.monotonic()+a.seconds
while time.monotonic()<end:
    run('shell','am','start','-n','org.visibledave.brain/.MainActivity','--ei','emidi-test','20')
    lines=run('logcat','-d','-s','BrainViewer:I','-v','threadtime').splitlines()
    entries=[line.split('EMIDI_ANDROID_TEST ',1)[1] for line in lines if 'EMIDI_ANDROID_TEST ' in line]
    if entries:
        record=json.loads(entries[-1]);records.append(record)
        print(json.dumps({key:record[key] for key in ['selected','playing','position','rms','peak']}),flush=True)
    time.sleep(.3)
Path(a.output).write_text(json.dumps(records,indent=2))
