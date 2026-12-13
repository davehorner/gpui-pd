"""Generate the app-owned help catalog without editing any upstream files."""
from pathlib import Path
import hashlib
import io
import json
import re
import subprocess
import zipfile
import importlib.util

spec = importlib.util.spec_from_file_location("help_inventory", Path(__file__).with_name("help-inventory.py"))
helper = importlib.util.module_from_spec(spec)
spec.loader.exec_module(helper)
spec = importlib.util.spec_from_file_location('help_dependencies', Path(__file__).with_name('help-dependencies.py'))
dependencies = importlib.util.module_from_spec(spec)
spec.loader.exec_module(dependencies)

root = Path(__file__).resolve().parent.parent
audit = {row['id']: row for row in json.loads((root/'patches/extensions/audit.json').read_text(encoding='utf-8'))}
examples = json.loads((root/'patches/pd-help.json').read_text(encoding='utf-8'))
for values in json.loads((root/'patches/extensions/catalog.json').read_text(encoding='utf-8')).values():
    examples.extend(values)
overrides = json.loads((root/'patches/help-metadata-overrides.json').read_text(encoding='utf-8'))
previous_path = root/'patches/help-metadata.json'
previous = {e['id']: e for e in json.loads(previous_path.read_text(encoding='utf-8'))['entries']} if previous_path.exists() else {}
descriptions = {e['name']: e['description'] for e in previous.values() if e['library'] == 'ELSE'}
if (root/'target/else-reference/.git').exists():
    archive = zipfile.ZipFile(io.BytesIO(subprocess.check_output([
        'git', '-C', str(root/'target/else-reference'), 'archive', '--format=zip',
        '5ccb4d0b0771473c14f8d0f0ec39b1487c13eb4c', 'Documentation/md-help'])))
    for path in archive.namelist():
        if path.endswith('.md'):
            text = archive.read(path).decode('utf-8', errors='replace')
            match = re.search(r'^description:\s*(.+)$', text, re.M)
            if match:
                descriptions[Path(path).stem] = match[1].strip().strip('"')

entries = []
for ordinal, example in enumerate(examples,1):
    if ordinal%100==0: print(f"Inventoried {ordinal}/{len(examples)} help patches", flush=True)
    name = example['title'].removesuffix('-help.pd')
    library = 'Vanilla' if example['id'].startswith('pd-help-') else ('ELSE' if example['id'].startswith('else-help-') else 'Cyclone')
    row = audit.get(example['id'])
    status = 'not_tested' if row is None else ('ok' if row['status'] == 'Load checked' else 'fail')
    sound = 'on_load' if row and row.get('finite') and row.get('peak', 0) > 0.00001 else 'unknown'
    description = descriptions.get(name) if library == 'ELSE' else None
    path = root/'patches'/example['path']
    if not path.exists() and library == 'Vanilla':
        path = root/'upstream/pure-data'/example['path']
    source_hash = None
    inventory = None
    file_dependencies = None
    if path.exists():
        data = path.read_bytes()
        source_hash = hashlib.sha256(data).hexdigest()
        inventory = helper.inventory(data.decode('utf-8', errors='replace'))
        file_dependencies = dependencies.scan(path, root, helper.records)
        inventory.pop('controls')  # Per-control details are discovered live; do not embed duplicate patch text.
        if not description:
            text = data.decode('utf-8', errors='replace')
            comments = re.findall(r'#X text \S+ \S+ ([\s\S]*?)(?<!\\);', text)
            comments = [re.sub(r'\s+', ' ', c.replace('\\,', ',').replace('\\;', ';')) for c in comments]
            description = next((c for c in comments if 45 < len(c) < 400 and not c.lower().startswith(('copyright', 'see also', 'part of', 'updated', 'for more'))), None)
    entry = {
        'id': example['id'], 'name': name, 'filename': example['title'],
        'library': library, 'path': example['path'],
        'description': description or previous.get(example['id'], {}).get('description') or f'{name} — original {library} help patch.',
        'source_sha256': source_hash,
        'inventory': inventory,
        'file_dependencies': file_dependencies,
        'interaction_test': {'status': 'not_tested', 'platform': None, 'controls_exercised': 0, 'steps_executed': 0},
        'sound_behavior': sound,
        'sound_evidence': 'Nonzero signal captured during native load/render audit; device audibility not checked.' if sound == 'on_load' else 'Sound behavior has not been classified; an initially silent render does not establish that this patch is silent.',
        'native_test': {
            'status': status, 'scope': 'Native load/render/GOP audit; not complete interaction testing.',
            'console_message_count': row.get('console_message_count') if row else None,
            'console_error_count': row.get('console_error_count') if row else None,
            'diagnostics': row.get('errors', []) if row else [],
        },
    }
    override = overrides.get(example['id'], {})
    for key in ('description', 'sound_behavior', 'sound_evidence'):
        if key in override:
            entry[key] = override[key]
    if 'native_test' in override:
        native_override = dict(override['native_test'])
        # A known regression result must never conceal a failing or missing audit.
        if status != 'ok' and native_override.get('status') in ('pass', 'ok'):
            native_override.pop('status')
        entry['native_test'].update(native_override)
    entry['interaction_tests'] = {}
    for platform in ('native','android','wasm'):
        result = {'status':'not_tested','platform':platform,'controls_exercised':0,'steps_executed':0}
        report_path = root/'patches/help-interactions'/f"{example['id']}.{platform}.json"
        if report_path.exists():
            report = json.loads(report_path.read_text(encoding='utf-8'))
            if report.get('source_sha256') == source_hash and report.get('platform') == platform:
                assert report['status'] in ('pass','fail','recorded','not_tested')
                result = report
                if platform == 'native' and report.get('status') == 'pass' and report.get('sound_observed_after_interaction') and not report.get('sound_observed_before_interaction') and sound != 'on_load':
                    entry['sound_behavior'] = 'after_interaction'
                    entry['sound_evidence'] = 'Nonzero output observed after recorded native control interactions, following an initially silent observation; see interaction test scope.'
        # Raw recordings remain in their report files; only compact summaries are embedded.
        entry['interaction_tests'][platform] = {k:v for k,v in result.items() if k not in ('steps','console','recording','recipe_to_review','unsupported_replay_events')}
    entry.pop('interaction_test')
    entry['audition_tests'] = dict(previous.get(example['id'], {}).get('audition_tests', {}))
    audition_dir = root/'patches/help-auditions'
    if ordinal == 1:
        saved_auditions = {}
        positive_auditions = {}
        baseline_auditions = {}
        for report_file in list(audition_dir.glob('*.json'))+list((root/'target/help-auditions').glob('*.json')):
            report = json.loads(report_file.read_text(encoding='utf-8'))
            report = {k:v for k,v in report.items() if k not in ('console','interactions')}
            if report.get('kind') == 'help-audition':
                key=(report.get('id'), report.get('platform'))
                if report.get('sound_behavior') in ('on_load','after_interaction') and not report.get('modified'):
                    if key not in positive_auditions or report.get('finished_at_ms',0)>positive_auditions[key].get('finished_at_ms',0):positive_auditions[key]=report
                if report.get('audit_mode')=='isolated_realtime':
                    if key not in baseline_auditions or (report.get('finished_at_ms',0),'.baseline.' in report.get('report_path',''))>(baseline_auditions[key].get('finished_at_ms',0),'.baseline.' in baseline_auditions[key].get('report_path','')):baseline_auditions[key]=report
                if report.get('evidence_only'):continue
                priority=lambda r:(bool(r.get('completed') or r.get('status')=='fail'),r.get('finished_at_ms',0),'.baseline.' in r.get('report_path',''))
                if key not in saved_auditions or priority(report)>priority(saved_auditions[key]):saved_auditions[key]=report
    entry['sound_tests'] = dict(previous.get(example['id'], {}).get('sound_tests', {}))
    for platform in ('native','android','wasm'):
        positive = positive_auditions.get((example['id'],platform))
        if positive and positive.get('source_sha256') == source_hash:entry['sound_tests'][platform]=positive
        prior=entry['sound_tests'].get(platform)
        if prior and prior.get('source_sha256') != source_hash:del entry['sound_tests'][platform]
        report = saved_auditions.get((example['id'],platform))
        if report and report.get('source_sha256') == source_hash:
            entry['audition_tests'][platform] = {k:v for k,v in report.items() if k not in ('console','interactions')}
        result = entry['audition_tests'].get(platform)
        if result and result.get('source_sha256') != source_hash: del entry['audition_tests'][platform]
    entry['baseline_tests'] = dict(previous.get(example['id'], {}).get('baseline_tests',{}))
    for platform in ('native','android','wasm'):
        baseline=baseline_auditions.get((example['id'],platform))
        if baseline and baseline.get('source_sha256')==source_hash:entry['baseline_tests'][platform]=baseline
    result = entry['baseline_tests'].get('native')
    if result and result.get('audit_mode') == 'isolated_realtime':
        status = 'fail' if result.get('status') != 'pass' else ('pass' if entry['native_test']['status']=='pass' else 'ok')
        entry['native_test'].update(status=status,scope=result['scope'],console_message_count=result.get('console_message_count'),console_error_count=result.get('console_error_count'))
        raw_file = Path(result.get('report_path',''))
        if raw_file.is_file():
            raw = json.loads(raw_file.read_text(encoding='utf-8'))
            entry['native_test']['diagnostics'] = list(dict.fromkeys(line for line in raw.get('console',[]) if line.startswith(('error:','Pd error:')) or "couldn't create" in line or 'connection failed' in line))
        if result.get('load_error'):entry['native_test']['diagnostics'].append(result['load_error'])
        if result.get('console_dropped'):entry['native_test']['diagnostics'].append(f"Console capture overflow: {result['console_dropped']} lines not retained")
    result = entry['audition_tests'].get('native')
    positive = entry['sound_tests'].get('native')
    if result and not result.get('modified') and result.get('sound_behavior') not in (None,'unknown'):
        observed=result['sound_behavior']
        if observed=='no_sound_observed' and positive:observed=positive['sound_behavior']
        if observed=='no_sound_observed' and override.get('sound_behavior') in ('on_load','after_interaction'):observed=override['sound_behavior']
        entry['sound_behavior'] = observed
        entry['sound_evidence'] = 'Captured native evidence; latest baseline audition is separate from preserved positive/interactive sound evidence.'
    assert entry['sound_behavior'] in ('on_load', 'after_interaction', 'silent', 'no_sound_observed', 'unknown')
    assert entry['native_test']['status'] in ('pass', 'ok', 'fail', 'not_tested')
    entries.append(entry)
entries.sort(key=lambda e: (e['name'].lower(), e['library'], e['id']))
assert len({entry['id'] for entry in entries}) == len(entries)
(root/'patches/help-metadata.json').write_text(json.dumps({'schema_version': 1, 'entries': entries}, indent=2, ensure_ascii=False)+'\n', encoding='utf-8')
print(f'Generated {len(entries)} help metadata entries; upstream files unchanged.')
