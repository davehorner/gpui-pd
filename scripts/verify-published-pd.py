"""Verify public archive checksums and compare their source files to this workspace."""
from pathlib import Path
import datetime,hashlib,io,json,tarfile,tomllib,urllib.request
root=Path(__file__).resolve().parent.parent
report={'verifiedAt':datetime.datetime.now(datetime.timezone.utc).isoformat(),'packages':[]}
for name in ['pd-engine-sys','pd-runtime','gpui-pd']:
    source=root if name=='gpui-pd' else root/'crates'/name
    version=tomllib.loads((source/'Cargo.toml').read_text(encoding='utf-8'))['package']['version']
    request=urllib.request.Request(f'https://crates.io/api/v1/crates/{name}/{version}',headers={'User-Agent':'gpui-pd published release verification (github.com/davehorner/gpui-pd)'})
    with urllib.request.urlopen(request,timeout=30) as response:data=json.load(response)['version']
    request=urllib.request.Request(f'https://static.crates.io/crates/{name}/{name}-{version}.crate',headers={'User-Agent':'gpui-pd published release verification'})
    with urllib.request.urlopen(request,timeout=30) as response:archive_bytes=response.read()
    checksum=hashlib.sha256(archive_bytes).hexdigest()
    assert data['checksum']==checksum,f'{name}: public archive checksum mismatch'
    assert not data['yanked'],f'{name}: version is yanked'
    source=root if name=='gpui-pd' else root/'crates'/name
    compared=0
    with tarfile.open(fileobj=io.BytesIO(archive_bytes),mode='r:gz') as package:
        for member in package.getmembers():
            if not member.isfile():continue
            relative=Path(*Path(member.name).parts[1:])
            if relative.as_posix() in ('Cargo.toml','Cargo.lock','.cargo_vcs_info.json'):continue
            local=source/('Cargo.toml' if relative.as_posix()=='Cargo.toml.orig' else relative)
            assert local.is_file(),f'{name}: published file missing locally: {relative}'
            assert local.read_bytes()==package.extractfile(member).read(),f'{name}: published source differs: {relative}'
            compared+=1
    archive=root/f'target/published-archives/{name}-{version}.crate'
    archive.parent.mkdir(parents=True,exist_ok=True);archive.write_bytes(archive_bytes)
    report['packages'].append({'name':name,'version':version,'url':f'https://crates.io/crates/{name}/{version}','sha256':checksum,'archiveBytes':len(archive_bytes),'publishedAt':data['created_at'],'yanked':False,'sourceFilesMatched':compared})
    print(f'Verified published {name} {version}: registry checksum and {compared} source files match',flush=True)
(root/'target/published-pd-releases.json').write_text(json.dumps(report,indent=2)+'\n')
