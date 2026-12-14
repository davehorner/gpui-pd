"""Record a native editor window, optionally delivering a model-assisted tour."""
import argparse
import datetime
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time
from assist_playback import ROOT,load_assist,play
from native_recording import NativeRecorder,outputs,build_capture
from assist_video import export_no_wait

spec=importlib.util.spec_from_file_location('native_player',ROOT/'scripts/play-assist-native.py');native=importlib.util.module_from_spec(spec);spec.loader.exec_module(native)
record=native.record


def perform_native(command,prompt,timeout,recorder):
    command('assistant',{'action':'ask','prompt':prompt})
    deadline=time.monotonic()+timeout
    previous=None
    try:
        while time.monotonic()<deadline:
            if recorder.process.poll() is not None:raise RuntimeError('Native capture stopped during the tour')
            state=json.loads(command('assistant'))
            chat=state.get('chat')
            if not isinstance(chat,dict):raise RuntimeError('Native assistant backend is unavailable')
            status=chat.get('status','')
            if status!=previous:
                print('Assistant: '+status,flush=True);previous=status
            if not chat.get('running') and not json.loads(command('speech')).get('speaking'):
                reply=next((message['content'] for message in reversed(chat.get('messages',[])) if message['role']=='assistant'),'')
                if not reply.strip() or not status.startswith('Connected with ChatGPT'):
                    raise RuntimeError(status or 'Native assistant returned no response')
                time.sleep(.5)
                return {'status':status,'reply':reply}
            time.sleep(.25)
        raise RuntimeError(f'Native assistant exceeded {timeout} seconds')
    except BaseException:
        command('assistant-stop');raise
    finally:
        command('assist',{'action':'stop'})


def capture(args,paths,command,tools):
    no_wait=getattr(args,'no_wait',False)
    metadata={'started':datetime.datetime.now().astimezone().isoformat(),'status':'recording','prompt':args.prompt if args.assist else None,
              'target':'native editor window','audio':'disabled' if args.no_audio else 'default output loopback, including other applications; no microphone'}
    capture_paths=dict(paths,video=paths['source_video']) if no_wait else paths
    recorder=NativeRecorder(capture_paths,command.native_pid,tools,args.fps,args.no_audio)
    timeline=False
    try:
        ready=recorder.ready()
        video_ready=time.monotonic()
        print(f'Recording: {paths["video"]}. Ctrl+C stops recording.',flush=True)
        if args.assist or no_wait:
            before_wall=time.time();before=time.monotonic()
            command('assist',{'action':'record','title':args.prompt[:120] if args.assist else paths['video'].stem,'prompt':args.prompt if args.assist else None,'include_model_wait':no_wait})
            after_wall=time.time()
            metadata['assist_video_offset_seconds']=((before_wall+after_wall)/2-ready['video_started_unix_seconds']) if isinstance(ready,dict) and 'video_started_unix_seconds' in ready else ((before+time.monotonic())/2-video_ready)
            metadata['model_wait_in_video']=True
            timeline=True
        if args.assist:
            metadata['assistant']=perform_native(command,args.prompt,args.timeout,recorder)
        elif args.replay:
            _,data=load_assist(args.replay)
            play(command,data,args.timeout)
        else:
            deadline=time.monotonic()+args.seconds if args.seconds else float('inf')
            while time.monotonic()<deadline:
                if recorder.process.poll() is not None:break
                time.sleep(.2)
        metadata['status']='completed'
    except KeyboardInterrupt:
        metadata['status']='interrupted'
    except BaseException as error:
        metadata['status']='failed';metadata['error']=str(error);raise
    finally:
        finalized=False
        try:
            try:
                if timeline:command('assist',{'action':'stop'})
            finally:
                try:
                    metadata['capture']=recorder.stop();finalized=True
                finally:
                    if timeline:
                        data=json.loads(command('assist',{'action':'export'}))
                        if args.assist:data['prompt']=args.prompt
                        if no_wait:
                            paths['source_timeline'].write_text(json.dumps(data),encoding='utf-8')
                            if finalized:
                                data,edit=export_no_wait(paths['source_video'],paths['video'],data,metadata['assist_video_offset_seconds'],sync_basis='Same-host wall clock at first captured frame; activity padding protects transitions; audio uses video timestamps')
                                metadata['edit']=edit;metadata['model_wait_in_video']=False
                                print(f"No-wait edit: {edit['source_duration_seconds']:.2f}s -> {edit['output_duration_seconds']:.2f}s; removed {edit['removed_seconds']:.2f}s",flush=True)
                        paths['timeline'].write_text(json.dumps(data),encoding='utf-8')
        except BaseException as error:
            metadata['status']='failed';metadata['error']=str(error);raise
        finally:
            metadata['finished']=datetime.datetime.now().astimezone().isoformat()
            paths['metadata'].write_text(json.dumps(metadata,indent=2)+'\n',encoding='utf-8')
            print(f'Saved recording details: {paths["metadata"]}',flush=True)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('filename',nargs='?');parser.add_argument('prompt',nargs='?')
    parser.add_argument('--no-wait',action='store_true');parser.add_argument('--assist',action='store_true');parser.add_argument('--recipe',action='store_true')
    parser.add_argument('--seconds',type=float,default=0);parser.add_argument('--fps',type=int,default=30)
    parser.add_argument('--no-audio',action='store_true');parser.add_argument('--timeout',type=int,default=600)
    parser.add_argument('--replay',help='Record playback of a saved assist without calling a model')
    group=parser.add_mutually_exclusive_group();group.add_argument('--app');group.add_argument('--standalone',action='store_true')
    args=parser.parse_args()
    if args.recipe:
        args.filename=os.environ.get('record_filename',args.filename);args.prompt=os.environ.get('record_prompt',args.prompt)
        args.seconds=float(os.environ.get('record_seconds',args.seconds))
    if not args.filename or (args.assist and not (args.prompt or '').strip()):parser.error('Provide filename, then prompt for --assist')
    if args.no_wait and args.replay:parser.error('--no-wait captures new activity; use --replay without --no-wait for an already-edited assist')
    if args.assist and args.replay:parser.error('Use --assist or --replay, not both')
    if args.seconds<0 or not 1<=args.fps<=60 or args.timeout<=0:parser.error('Expected seconds >= 0, fps 1..60 and timeout > 0')
    if args.assist and not (os.environ.get('GPUI_PD_CODEX') or shutil.which('codex')):raise RuntimeError('Install Codex and sign in before recording a model-assisted tour')
    if args.replay:load_assist(args.replay)
    if args.no_wait and not (os.environ.get('FFPROBE') or shutil.which('ffprobe')):raise RuntimeError('Install ffprobe on PATH or set FFPROBE for no-wait editing')
    paths=outputs(args.filename,no_wait=args.no_wait);tools=build_capture()
    app=native.shell_app(args.app,args.standalone)
    with native.native_editor(app,allow_model=args.assist) as command:
        with record.recording_display(command,False,args.assist or bool(args.replay)):
            capture(args,paths,command,tools)


if __name__=='__main__':
    try:main()
    except KeyboardInterrupt:print('Recording stopped.',file=sys.stderr);sys.exit(130)
    except (RuntimeError,OSError,ValueError,subprocess.SubprocessError) as error:print(error,file=sys.stderr);sys.exit(1)
