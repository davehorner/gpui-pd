"""Replay a saved Android assist with the relay's model backend disabled."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import time
from android_recording import AndroidRecording, PACKAGE, ROOT

spec=importlib.util.spec_from_file_location('record_android',ROOT/'scripts/record-android.py')
record=importlib.util.module_from_spec(spec)
spec.loader.exec_module(record)


from assist_playback import load_assist, play
import assist_playback as playback


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('filename',nargs='?')
    parser.add_argument('--serial',default='')
    parser.add_argument('--package',default=PACKAGE)
    parser.add_argument('--timeout',type=float)
    parser.add_argument('--recipe',action='store_true')
    args=parser.parse_args()
    if args.recipe:
        args.filename=os.environ.get('assist_filename',args.filename)
        args.serial=os.environ.get('assist_serial',args.serial)
    if not args.filename:parser.error('Provide an assist filename')
    if args.timeout is not None and args.timeout<=0:parser.error('timeout must be positive')
    path,data=load_assist(args.filename)
    serial=record.device(args.serial)
    print(f'Playing {path} on {serial}; model backend disabled.',flush=True)
    with AndroidRecording(serial,args.package,allow_model=False) as services:
        command,_=record.connect(services.url,'',serial)
        with record.recording_display(command,True,data.get('initial_speech') is not False):
            play(command,data,args.timeout or data['duration_ms']/1000+120)


if __name__=='__main__':
    try:main()
    except KeyboardInterrupt:
        print('Playback stopped.',file=sys.stderr)
        sys.exit(130)
    except (RuntimeError,OSError,ValueError,subprocess.SubprocessError) as error:
        print(error,file=sys.stderr)
        sys.exit(1)
