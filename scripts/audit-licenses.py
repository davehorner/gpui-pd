"""Fail closed on copyleft declarations and unreviewed source/help inventory changes.

This is a distribution audit of the Git/Cargo source tree, not a legal opinion
or a scan of external SDK installations and ignored build/cache directories.
"""
from pathlib import Path
import hashlib,json,re,subprocess,tomllib
ROOT=Path(__file__).resolve().parent.parent
COPYLEFT=re.compile(r'GNU\s+(?:Lesser\s+|Affero\s+)?General\s+Public\s+License|SPDX-License-Identifier:[^\n]*(?:AGPL|LGPL|GPL)-[0-9]|licen[cs]e\s*[:=]\s*["\']?(?:AGPL|LGPL|GPL)(?:-|\s|["\'])',re.I)
ALLOWED={'WTFPL','BSD-3-Clause AND WTFPL','LicenseRef-Public-Domain','MIT AND WTFPL','MIT','BSD-3-Clause'}
files=[p for p in subprocess.check_output(['git','ls-files','--cached','--others','--exclude-standard','-z'],cwd=ROOT).decode().split('\0') if p]
failures=[]
for name in files:
    path=ROOT/name
    if not path.is_file():continue
    text=path.read_bytes().decode('utf-8',errors='replace')
    if COPYLEFT.search(text):failures.append('Copyleft declaration: '+name)
for library in ('else','cyclone'):
    base=ROOT/'crates/pd-engine-sys/vendor'/library
    manifest=json.loads((base/'manifest.json').read_text())
    for entry in manifest['files']:
        if entry['license'] not in ALLOWED:failures.append('Unapproved source license: '+entry['path'])
        if hashlib.sha256((base/entry['path']).read_bytes()).hexdigest()!=entry['sha256']:failures.append('Source hash changed: '+entry['path'])
pin=json.loads((ROOT/'help-release.json').read_text())
for library,record in pin['packs'].items():
    if library not in ('vanilla','else','cyclone') or not re.fullmatch('[a-f0-9]{64}',record['sha256']):failures.append('Unreviewed help release pin')
reviewed=pin['packs']
# Check the exact Cargo include lists as well as the repository inventory.
for manifest in ('Cargo.toml','crates/pd-engine-sys/Cargo.toml','crates/pd-runtime/Cargo.toml'):
    data=tomllib.loads((ROOT/manifest).read_text());license=data['package']['license']
    if re.search(r'(?<![A-Z])(?:AGPL|LGPL|GPL)(?:-|\b)',license):failures.append('Copyleft package license: '+manifest)
report=dict(schema_version=1,repository_files=len(files),pinned_help_packs=len(reviewed),help_release=pin["version"],source_manifests=2,failures=failures,
            scope='Git/Cargo distribution source and help. External SDK/toolchain installations and ignored caches are not repository content.')
destination=ROOT/'target/license-audit.json';destination.parent.mkdir(exist_ok=True);destination.write_text(json.dumps(report,indent=2)+'\n')
if failures:raise SystemExit('\n'.join(failures))
print(f"PASS license gate: {len(files)} repository files, {len(reviewed)} pinned optional help packs, reviewed permissive source manifests")
