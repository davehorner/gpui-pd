"""Window-only Windows Graphics Capture plus output-loopback audio."""
import json
import os
from pathlib import Path
import shutil
import subprocess
import time
from assist_playback import ROOT


def outputs(filename, *, no_wait=False):
    video=Path(filename).expanduser()
    if not video.is_absolute():video=ROOT/'target/recordings'/video
    if not video.suffix:video=video.with_suffix('.mp4')
    if video.suffix.lower()!='.mp4':raise RuntimeError('Recording filename must end in .mp4')
    video=video.resolve()
    paths={'video':video,'log':video.with_suffix('.capture.log'),'metadata':video.with_suffix('.recording.json'),'timeline':video.with_suffix('.assist.json'),
           'raw_video':video.with_suffix('.capture.mp4'),'raw_audio':video.with_suffix('.capture.wav')}
    if no_wait:
        paths.update({key:video.with_suffix(suffix) for key,suffix in [('source_video','.raw.mp4'),('source_timeline','.raw.assist.json'),('edit','.edit.json'),('activity','.activity.json'),('filter','.ffmpeg-filter.txt')]})
    for path in paths.values():
        if path.exists():raise RuntimeError(f'Refusing to overwrite {path}')
    video.parent.mkdir(parents=True,exist_ok=True)
    return paths


def build_capture():
    if os.name!='nt':raise RuntimeError('Native window recording currently supports Windows 10 1903+; playback remains cross-platform')
    ffmpeg=os.environ.get('FFMPEG') or shutil.which('ffmpeg')
    if not ffmpeg:raise RuntimeError('Install FFmpeg on PATH or set FFMPEG')
    subprocess.run(['cargo','build','--locked','--no-default-features','--features','native-recording','--bin','gpui-pd-capture'],cwd=ROOT,check=True)
    metadata=json.loads(subprocess.check_output(['cargo','metadata','--locked','--no-deps','--format-version','1'],cwd=ROOT,text=True))
    return Path(metadata['target_directory'])/'debug/gpui-pd-capture.exe',ffmpeg


class NativeRecorder:
    def __init__(self,paths,pid,tools,fps=30,no_audio=False):
        self.paths,self.ffmpeg,self.no_audio=paths,tools[1],no_audio
        self.log=paths['log'].open('w',encoding='utf-8')
        try:
            self.process=subprocess.Popen([str(tools[0]),str(pid),str(paths['raw_video']),str(paths['raw_audio']),str(fps),'silent' if no_audio else 'audio'],
                stdin=subprocess.PIPE,stdout=self.log,stderr=subprocess.STDOUT,cwd=ROOT,
                creationflags=subprocess.CREATE_NO_WINDOW if os.name=='nt' else 0)
        except BaseException:
            self.log.close();raise
        self.state=None
    def messages(self):
        messages=[]
        for line in self.paths['log'].read_text(encoding='utf-8',errors='replace').splitlines():
            try:value=json.loads(line)
            except ValueError:continue
            if isinstance(value,dict):messages.append(value)
        return messages
    def ready(self):
        deadline=time.monotonic()+40
        while time.monotonic()<deadline:
            if self.process.poll() is not None:raise RuntimeError(f'Native capture failed; see {self.paths["log"]}')
            self.state=next((v for v in self.messages() if v.get('ready')),None)
            if self.state:return self.state
            time.sleep(.1)
        raise RuntimeError(f'Native capture did not become ready; see {self.paths["log"]}')
    def stop(self):
        try:
            if self.process.poll() is None:
                try:self.process.stdin.write(b'q\n');self.process.stdin.flush()
                except (BrokenPipeError,OSError):pass
                try:self.process.wait(timeout=45)
                except subprocess.TimeoutExpired:
                    self.process.kill();self.process.wait();raise RuntimeError('Native capture did not finalize; raw tracks preserved')
            if self.process.returncode!=0:raise RuntimeError(f'Native capture failed; see {self.paths["log"]}')
        finally:
            if self.process.stdin:self.process.stdin.close()
            self.log.close()
        finished=next((v for v in reversed(self.messages()) if v.get('finished')),None)
        if not finished or not self.state:raise RuntimeError('Native capture produced no completed frames')
        duration=finished['duration_seconds']
        args=[self.ffmpeg,'-hide_banner','-loglevel','error','-n','-i',str(self.paths['raw_video'])]
        if not self.no_audio:args+=['-ss',str(self.state['video_start_seconds']),'-i',str(self.paths['raw_audio']),'-map','0:v:0','-map','1:a:0','-af','apad','-c:a','aac','-b:a','192k']
        args+=['-vf',f'tpad=stop_mode=clone:stop_duration={duration},pad=ceil(iw/2)*2:ceil(ih/2)*2','-t',str(duration),
               '-c:v','libx264','-preset','veryfast','-crf','18','-pix_fmt','yuv420p','-movflags','+faststart',str(self.paths['video'])]
        subprocess.run(args,check=True)
        for key in ['raw_video','raw_audio']:
            if self.paths[key].is_file():self.paths[key].unlink()
        return {**self.state,**finished,'audio_source':'none' if self.no_audio else 'default speaker output loopback; no microphone'}
