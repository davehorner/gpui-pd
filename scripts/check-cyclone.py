"""Verify the curated Cyclone source/license allowlist without changing it."""
from pathlib import Path
import hashlib, json, re
root=Path(__file__).resolve().parent.parent/'crates/pd-engine-sys/vendor/cyclone'
manifest=json.loads((root/'manifest.json').read_text())
assert {p.relative_to(root).as_posix() for p in root.rglob('*') if p.suffix in ('.c','.h','.pd')} == {f['path'] for f in manifest['files']}
for item in manifest['files']:
    data=(root/item['path']).read_bytes()
    assert hashlib.sha256(data).hexdigest()==item['sha256'],item['path']
    assert item['license']=='BSD-3-Clause'
    assert not re.search(r'GNU General|GNU Lesser|GNU Affero|SuperCollider',data.decode(),re.I),item['path']
assert 'Redistribution and use in source and binary forms' in (root/'LICENSE.txt').read_text()
print(f"Verified {len(manifest['files'])} pinned BSD Cyclone files")
