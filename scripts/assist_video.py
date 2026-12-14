"""Activity-based video editing with an explicit source/output time map."""
import copy
import json
import os
from pathlib import Path
import re
import subprocess


def merge_ranges(ranges, duration, gap=1.5):
    result=[]
    for start,end in sorted((max(0.,a),min(duration,b)) for a,b in ranges if b>a):
        if end<=start:continue
        if result and start-result[-1][1]<=gap:result[-1][1]=max(result[-1][1],end)
        else:result.append([start,end])
    return result


def activity_ranges(recording, offset, duration):
    ranges=[[0,min(.5,duration)],[max(0,duration-.8),duration]]
    last={};speaking=None
    for sample in recording.get('activity',[]):
        t=sample['wall_ms']/1000+offset;data=sample['data']
        if sample['kind']=='state':
            if data.get('speaking') and speaking is None:speaking=t
            if not data.get('speaking') and speaking is not None:
                ranges.append([speaking-.35,t+.7]);speaking=None
        if sample['kind']=='input':ranges.append([t-.35,t+.8])
        if sample['kind']!='event':continue
        action=data['action'];argument=data.get('argument','')
        if action in ('user-pointer','agent-pointer'):
            try:pointer=json.loads(argument) if argument else {'visible':False}
            except ValueError:continue
            visible=pointer.get('visible',True)
            position=(pointer.get('x'),pointer.get('y'),pointer.get('space'),pointer.get('pressed',False))
            if visible and position!=last.get(action):ranges.append([t-.35,t+.8])
            if not visible and last.get(action) is not None:ranges.append([t-.2,t+.2])
            last[action]=position if visible else None
        elif action not in ('assist-caption','status','speech'):
            ranges.append([t-.4,t+1.])
    if speaking is not None:ranges.append([speaking-.35,duration])
    return ranges


def audible_ranges(video,duration,has_audio):
    if not has_audio:return []
    result=subprocess.run([os.environ.get('FFMPEG','ffmpeg'),'-hide_banner','-i',str(video),'-vn','-af','silencedetect=noise=-45dB:d=0.35',
                           '-f','null','-'],capture_output=True,text=True,check=True)
    silent=[];start=None
    for line in result.stderr.splitlines():
        match=re.search(r'silence_(start|end):\s*([0-9.eE+-]+)',line)
        if not match:continue
        if match[1]=='start':start=float(match[2])
        elif start is not None:silent.append([start,float(match[2])]);start=None
    if start is not None:silent.append([start,duration])
    active=[];cursor=0.
    for start,end in silent:
        if start-cursor>=.01:active.append([max(0,cursor-.2),min(duration,start+.3)])
        cursor=end
    if duration-cursor>=.01:active.append([max(0,cursor-.2),duration])
    return active


def time_map(t,ranges):
    output=0.
    for start,end in ranges:
        if t<start:return output
        if t<=end:return output+t-start
        output+=end-start
    return output


def compact_recording(recording,ranges,offset,report):
    result=copy.deepcopy(recording)
    # no-wait capture explicitly uses the source wall clock for replay events.
    for event in result['events']:
        event['at_ms']=round(max(0,time_map(event['at_ms']/1000+offset,ranges)-time_map(offset,ranges))*1000)
    for sample in result.get('activity',[]):
        sample['at_ms']=round(max(0,time_map(sample['wall_ms']/1000+offset,ranges)-time_map(offset,ranges))*1000)
    result['duration_ms']=max([round(max(0,sum(b-a for a,b in ranges)-time_map(offset,ranges))*1000),
                               *[e['at_ms'] for e in result['events']]])
    result['media_edit']=report
    return result


def export_no_wait(raw_video,output,recording,offset,*,sync_basis=None):
    raw_video,output=Path(raw_video),Path(output)
    info=json.loads(subprocess.check_output([os.environ.get('FFPROBE','ffprobe'),'-v','error','-show_streams','-show_format','-of','json',str(raw_video)]))
    duration=float(info['format']['duration']);has_audio=any(s['codec_type']=='audio' for s in info['streams'])
    if not recording.get('activity'):raise RuntimeError('No activity metadata; update the editor before no-wait recording')
    ranges=merge_ranges(activity_ranges(recording,offset,duration)+audible_ranges(raw_video,duration,has_audio),duration)
    report={'version':1,'source_duration_seconds':duration,'output_duration_seconds':sum(b-a for a,b in ranges),
            'removed_seconds':duration-sum(b-a for a,b in ranges),'assist_video_offset_seconds':offset,
            'sync':sync_basis or 'host-monotonic estimate; activity padding protects transitions; audio uses video timestamps',
            'rules':{'keep':'user/virtual pointer movement, meaningful edits, narration, audible Pd output',
                     'audio_threshold_db':-45,'minimum_audio_activity_seconds':.01,'merge_idle_gaps_under_seconds':1.5},'ranges':[]}
    cursor=0.
    for start,end in ranges:
        report['ranges'].append({'source_start':start,'source_end':end,'output_start':cursor,'output_end':cursor+end-start});cursor+=end-start
    graph=[];labels=[]
    for n,(start,end) in enumerate(ranges):
        graph.append(f'[0:v]trim=start={start:.6f}:end={end:.6f},setpts=PTS-STARTPTS[v{n}]')
        if has_audio:graph.append(f'[0:a]atrim=start={start:.6f}:end={end:.6f},asetpts=PTS-STARTPTS[a{n}]')
        labels.append(f'[v{n}]'+(f'[a{n}]' if has_audio else ''))
    graph.append(''.join(labels)+f'concat=n={len(ranges)}:v=1:a={int(has_audio)}[v]'+('[a]' if has_audio else ''))
    script=output.with_suffix('.ffmpeg-filter.txt');script.write_text(';\n'.join(graph),encoding='utf-8')
    args=[os.environ.get('FFMPEG','ffmpeg'),'-hide_banner','-loglevel','error','-n','-i',str(raw_video),'-filter_complex_script',str(script),'-map','[v]']
    if has_audio:args+=['-map','[a]','-c:a','aac','-b:a','192k']
    args+=['-c:v','libx264','-preset','veryfast','-crf','18','-pix_fmt','yuv420p','-fps_mode','vfr','-movflags','+faststart',str(output)]
    subprocess.run(args,check=True)
    output.with_suffix('.edit.json').write_text(json.dumps(report,indent=2)+'\n',encoding='utf-8')
    output.with_suffix('.activity.json').write_text(json.dumps({'activity':recording['activity'],'edit':report},indent=2)+'\n',encoding='utf-8')
    return compact_recording(recording,ranges,offset,report),report
