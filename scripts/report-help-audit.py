"""Summarize the full native audition run, including Vanilla and saved evidence."""
from collections import Counter
import json
import wave
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
run=json.loads((ROOT/'target/all-help-audit.json').read_text(encoding='utf-8'))
metadata={e['id']:e for e in json.loads((ROOT/'patches/help-metadata.json').read_text(encoding='utf-8'))['entries']}
assert len(run)==len(metadata)==982
assert {r['id'] for r in run}==set(metadata)
text=['# Complete native Help audition audit','',
      'All 982 original help patches were tested in isolated native processes: three seconds of paced stereo rendering at 48 kHz, DSP enabled and output audition gain 0.55. No automatic control clicks. Upstream help and companions were not edited.','',
      'Pass means the scoped load/audio/console check succeeded; it does not certify all interactions, hardware, Android or WASM. No sound observed is an initial-run observation, not a claim that a patch cannot make sound.','',
      '| Library | Tested | Pass | Fail | Sound on load | No sound in automatic run |',
      '| --- | ---: | ---: | ---: | ---: | ---: |']
missing=Counter();failure_rows=[]
for library in ('Vanilla','ELSE','Cyclone'):
    rows=[r for r in run if metadata[r['id']]['library']==library]
    statuses=Counter(r['status'] for r in rows);sounds=Counter(r['sound_behavior'] for r in rows)
    text.append(f"| {library} | {len(rows)} | {statuses['pass']} | {statuses['fail']} | {sounds['on_load']} | {sounds['no_sound_observed']} |")
for r in run:
    audio=r.get('audio',{});assert Path(audio['path']).is_file(),r['id']
    with wave.open(audio['path'],'rb') as wav:assert wav.getnchannels()==2 and wav.getsampwidth()==2 and wav.getframerate()==48000 and wav.getnframes()==audio['recorded_frames'],r['id']
    path=Path(r['report_path']);assert path.is_file(),r['id']
    raw=json.loads(path.read_text(encoding='utf-8'));lines=raw.get('console',[])
    classes={lines[i-1].split(': ',1)[-1].split()[0] for i,line in enumerate(lines) if "couldn't create" in line and i and lines[i-1].split(': ',1)[-1].split()}
    missing.update(classes)
    if r['status']!='pass':
        errors=list(dict.fromkeys(line for line in lines if line.startswith(('error:','Pd error:')) or 'connection failed' in line))
        detail='; '.join(errors[:2]) or r.get('load_error','Audit incomplete')
        failure_rows.append((metadata[r['id']]['library'],r['id'],', '.join(sorted(classes)),detail))
text+=['',f"{len(run)} WAV recordings and {len(run)} full console/result JSON files were verified on disk in `target/help-auditions`. Counts include repeated console messages. Total captured console errors: {sum(r.get('console_error_count',0) for r in run)}.",'',
       'Metadata in `patches/help-metadata.json` contains every result. Known positive sound after manual interaction is preserved separately in `sound_tests`, even when the automatic baseline is silent. The catalog filters use that combined evidence; the table above reports only this automatic run.','',
       '## Most frequent missing classes','','| Class | Affected help patches |','| --- | ---: |']
text += [f'| `{name}` | {count} |' for name,count in missing.most_common(35)]
text += ['','## Failed auditions','','These are captured failures, including optional or currently unavailable objects. Open a result JSON to inspect every console line and the matching WAV.','','| Library | Help ID | Missing classes | First diagnostics |','| --- | --- | --- | --- |']
for lib,id,classes,detail in sorted(failure_rows):text.append(f"| {lib} | `{id}` | {classes.replace('|','&#124;')} | {detail.replace('|','&#124;')} |")
(ROOT/'docs/help-audition-audit.md').write_text('\n'.join(text)+'\n',encoding='utf-8')
print(f"Verified {len(run)} result files and WAVs; wrote docs/help-audition-audit.md")
