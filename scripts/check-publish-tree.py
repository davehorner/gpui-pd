"""Reject medical data, app checkouts and generated/private files in the Git index."""
from pathlib import Path
import json,subprocess
root=Path(__file__).resolve().parent.parent
raw=subprocess.check_output(['git','diff','--cached','--name-only','--diff-filter=ACMR','-z'],cwd=root)
names=[name.decode('utf-8') for name in raw.split(b'\0') if name]
assert names,'No staged files to review'
blocked_roots={'vendor','target','dist','upstream','.tools','data','dicom','node_modules'}
medical=('.dcm','.dicom','.dcm.gz','.ima','.nii','.nii.gz','.nrrd','.mha','.mhd')
records=[]
for name in names:
    path=Path(name);parts=[p.lower() for p in path.parts]
    assert parts[0] not in blocked_roots,f'Excluded tree staged: {name}'
    assert not name.lower().endswith(medical),f'Medical image staged: {name}'
    assert 'dicom' not in parts,f'DICOM directory staged: {name}'
    assert name!='music-pairing.png',f'Pairing credential image staged: {name}'
    content=subprocess.check_output(['git','show',':'+name],cwd=root)
    assert content[128:132]!=b'DICM',f'DICOM header found: {name}'
    records.append({'path':name,'bytes':len(content)})
destination=root/'target/github-publish-files.json';destination.parent.mkdir(exist_ok=True)
destination.write_text(json.dumps({'files':records,'totalBytes':sum(r['bytes'] for r in records),'dicomFiles':0,'vendoredAppFiles':0},indent=2)+'\n')
print(f'PASS staged source review: {len(records)} files, {sum(r["bytes"] for r in records):,} bytes; no DICOM data or vendored app files')
print(destination)
