"""Verify saved song, observed document concurrency, and full audio render."""
import json,zipfile
from pathlib import Path
root=Path(__file__).resolve().parents[1]
folder=root/'examples/groups/iron-current'
progress=json.loads((root/'target/iron-current-progress.json').read_text(encoding='utf-8'))
render=json.loads((folder/'Iron Current.render.json').read_text(encoding='utf-8'))
user_archive=root/'patches/Group.pd-group.zip'
with zipfile.ZipFile(user_archive) as archive:
    manifest=json.loads(archive.read('group/pd-group.json'))
checks={
    'four_simultaneous_native_workers':progress['max_workers']>=4,
    'all_parts_spoke':set(range(1,5))<=set(progress['speaking']),
    'all_parts_moved_during_speech':set(range(1,5))<=set(progress['moving_during_speech']),
    'exact_video_duration':render['frames']==16399728 and render['sample_rate']==48000,
    'nonzero_master':render['rms']>0.00001,
    'no_clipping':render['clipped_samples']==0,
    'finite_audio':render['nonfinite_samples']==0,
    'clean_render_consoles':render['console_errors']==0,
    'four_audible_parts':all(d['rms']>0.00001 for d in render['documents'] if d['key'] in range(1,5)) and len([d for d in render['documents'] if d['key'] in range(1,5)])==4,
    'four_independent_routes':len(render['routes'])==4 and len({tuple(r['channels']) for r in render['routes']})==4,
    'group_saved':manifest['id']=='iron-current',
    'six_documents_saved':sum(len(p['documents']) for p in manifest['workspace']['panes'])==6,
    'group_archive_saved':user_archive.exists(),
}
result=dict(passed=all(checks.values()),checks=checks,reference_seconds=341.661,reference_metadata=dict(key='Bb minor',bpm=144,meter='4/4'),audio_perception_available=False)
(folder/'verification.json').write_text(json.dumps(result,indent=2)+'\n',encoding='utf-8')
print(json.dumps(result,indent=2))
raise SystemExit(0 if result['passed'] else 1)
