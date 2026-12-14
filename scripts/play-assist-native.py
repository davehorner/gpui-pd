"""Open a native Pd editor and replay an assist with the model backend disabled."""
import argparse
from contextlib import contextmanager
import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.error
import uuid
from assist_playback import ROOT, load_assist, play

spec=importlib.util.spec_from_file_location('record_android',ROOT/'scripts/record-android.py')
record=importlib.util.module_from_spec(spec);spec.loader.exec_module(record)
spec=importlib.util.spec_from_file_location('playback_mcp',ROOT/'scripts/test-mcp.py')
mcp=importlib.util.module_from_spec(spec);spec.loader.exec_module(mcp)


def shell_app(app=None,standalone=False):
    if standalone:return None
    if app:
        path=Path(app).expanduser().resolve()
        if not (path/'gpui-shell.json').is_file():raise RuntimeError('Expected a shell app directory containing gpui-shell.json')
        return path
    path=ROOT.parent/'gpui-pd-chord-bank/app'
    return path if (path/'gpui-shell.json').is_file() else None


@contextmanager
def native_editor(app, *, allow_model=False):
    directory=ROOT/'target/native-playback'/uuid.uuid4().hex
    directory.mkdir(parents=True)
    binary_name='gpui-pd-shell' if app else 'gpui-pd'
    binary=directory/(binary_name+('.exe' if os.name=='nt' else ''))
    features='mcp,ext-else,ext-cyclone,help-none,'+('shell-bindings' if app else 'bundled-library')
    print('Building native playback editor...',flush=True)
    subprocess.run(['cargo','rustc','--locked','--no-default-features','--features',features,'--bin',binary_name,'--','-o',str(binary)],cwd=ROOT,check=True)
    info=directory/'endpoint.json'
    env=dict(os.environ,GPUI_PD_DISABLE_MODEL='1',GPUI_PD_MCP_PORT='0',GPUI_PD_MCP_INFO_FILE=str(info))
    if allow_model:
        env.pop('GPUI_PD_DISABLE_MODEL',None)
    else:
        env.pop('GPUI_PD_CODEX',None)
    env.pop('GPUI_PD_MCP_BRIDGE_TOKEN',None)
    args=[str(binary)]+(['run','-d',str(app)] if app else [])
    log=(directory/'editor.log').open('w',encoding='utf-8')
    child=subprocess.Popen(args,cwd=ROOT,env=env,stdout=log,stderr=subprocess.STDOUT,
                           creationflags=subprocess.CREATE_NO_WINDOW if os.name=='nt' else 0)
    ready=False
    try:
        deadline=time.monotonic()+90
        while time.monotonic()<deadline:
            if child.poll() is not None:raise RuntimeError(f'Native editor exited; see {directory / "editor.log"}')
            if info.is_file():
                try:
                    client=mcp.Client(json.loads(info.read_text(encoding='utf-8'))['url'])
                    available=json.loads(client.tool('list_workspaces',{}))
                    workspaces={w['id']:w for w in available if w['ready']}
                    workspace=next((key for key in ['patch-app','editor'] if key in workspaces),None)
                    if workspace:
                        def command(action,argument=''):
                            return client.command(workspace,action,argument if isinstance(argument,str) else json.dumps(argument))
                        state=json.loads(command('assistant',{'action':'poll'}))
                        if any(r['status']=='waiting' for r in state['requests']):raise RuntimeError('The editor has a pending assistant request')
                        status=json.loads(command('assist'))
                        if status['playing'] or status['recording']:raise RuntimeError('The editor is already playing/recording an assist')
                        command.native_pid=child.pid
                        command.native_process=child
                        command.endpoint=json.loads(info.read_text())["url"]
                        ready=True
                        print(f'Native editor ready ({workspace}); model backend {"enabled" if allow_model else "disabled"}. Logs: {directory}',flush=True)
                        break
                except (OSError,urllib.error.URLError,json.JSONDecodeError):
                    pass
            time.sleep(.2)
        if not ready:raise RuntimeError(f'Native editor did not become ready; see {directory / "editor.log"}')
        yield command
    finally:
        # Keep the visible editor open after playback; only stop a failed startup.
        if not ready and child.poll() is None:
            child.terminate()
            try:child.wait(timeout=10)
            except subprocess.TimeoutExpired:child.kill();child.wait()
        log.close()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('filename',nargs='?')
    parser.add_argument('--recipe',action='store_true')
    group=parser.add_mutually_exclusive_group()
    group.add_argument('--app',help='Shell app directory containing gpui-shell.json')
    group.add_argument('--standalone',action='store_true',help='Use the standalone gpui-pd editor')
    parser.add_argument('--timeout',type=float)
    args=parser.parse_args()
    if args.recipe:args.filename=os.environ.get('assist_filename',args.filename)
    if not args.filename:parser.error('Provide an assist filename')
    if args.timeout is not None and args.timeout<=0:parser.error('timeout must be positive')
    path,data=load_assist(args.filename)
    app=shell_app(args.app,args.standalone)
    print(f'Playing {path} in {app or "standalone gpui-pd"}; no model calls.',flush=True)
    with native_editor(app) as command:
        with record.recording_display(command,True,data.get('initial_speech') is not False):
            play(command,data,args.timeout or data['duration_ms']/1000+120)


if __name__=='__main__':
    try:main()
    except KeyboardInterrupt:
        print('Playback stopped.',file=sys.stderr);sys.exit(130)
    except (RuntimeError,OSError,ValueError,subprocess.SubprocessError) as error:
        print(error,file=sys.stderr);sys.exit(1)
