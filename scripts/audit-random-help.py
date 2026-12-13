"""Audition every rand/random help across Vanilla, ELSE and Cyclone, plus chance and dependencies."""
import json, subprocess, sys
from pathlib import Path

root = Path(__file__).resolve().parent.parent
metadata = json.loads((root / 'patches/help-metadata.json').read_text(encoding='utf-8'))
ids = [e['id'] for e in metadata['entries'] if e['name'].startswith('rand')
       or e['name'] in ('chance', 'chance~', 'gatenorm', 'pluck~', 'voices~')]
args = [sys.executable, str(root / 'scripts/audit-all-help.py'), '--seconds', '3', '--jobs', '4']
for id in ids:
    args += ['--only', id]
subprocess.run(args, cwd=root, check=True)
subprocess.run([sys.executable, str(root / 'scripts/report-help-audit.py')], cwd=root, check=True)
results = [r for r in json.loads((root / 'target/all-help-audit.json').read_text(encoding='utf-8')) if r['id'] in ids]
assert len(results) == len(ids)
(root / 'target/random-family-audit.json').write_text(json.dumps(results, indent=2) + '\n', encoding='utf-8')
random_ids = {e['id'] for e in metadata['entries'] if e['name'].startswith('rand')}
failed = [r for r in results if r['status'] != 'pass']
for r in results:
    print(f"{r['status']}: {r['id']} - {r.get('console_error_count', 0)} console errors")
assert not failed, f"{len(failed)} random-family/dependency help checks still fail; inspect target/random-family-audit.json"
print(f"All {len(random_ids)} random-family help patches pass; dependency results are listed above.")
