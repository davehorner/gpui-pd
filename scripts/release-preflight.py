"""Inspect release metadata and exact Cargo package file lists; never publish."""
import argparse,hashlib,json,subprocess,tomllib,urllib.request,urllib.error
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
PACKAGES={'pd-engine-sys':ROOT/'crates/pd-engine-sys','pd-runtime':ROOT/'crates/pd-runtime','gpui-pd':ROOT}
p=argparse.ArgumentParser();p.add_argument('--emidi',type=Path,help='Optional e_midi crate checkout to verify independently');p.add_argument('--registry',action='store_true');p.add_argument('--publishing',action='store_true',help='Require crates.io publication configuration instead of the preparation gate');args=p.parse_args()
report={'repository':'https://github.com/davehorner/gpui-pd','packages':[]}
for name,folder in PACKAGES.items():
    metadata=tomllib.loads((folder/'Cargo.toml').read_text())['package']
    for key in ['name','version','description','license','readme','repository','documentation','rust-version','keywords','categories']:
        assert metadata.get(key),f'{name}: missing {key}'
    assert metadata['repository']==report['repository']
    if args.publishing:assert metadata['publish']==['crates-io'],f'{name}: publication must target crates.io only'
    else:assert metadata['publish'] is False,f'{name}: preparation must retain the upload gate (use --publishing for an authorized release)'
    assert (folder/metadata['readme']).is_file()
    listed=[name.replace('\\','/') for name in subprocess.check_output(['cargo','package','--manifest-path',str(folder/'Cargo.toml'),'--list','--allow-dirty','--offline'],text=True,cwd=ROOT).splitlines()]
    files=[path for path in listed if (folder/path).is_file()]
    assert 'README.md' in files and 'LICENSE' in files
    if name in ('pd-engine-sys','pd-runtime'):assert 'LICENSE-FFT.txt' in files
    assert not any(path.startswith(('target/','node_modules/','vendor/1-visible-dave/','patches/music/')) for path in files)
    digest=hashlib.sha256()
    for path in files:digest.update(path.encode()+b'\0'+(folder/path).read_bytes())
    result={'name':name,'version':metadata['version'],'rustVersion':metadata['rust-version'],'files':len(files),'sourceBytes':sum((folder/path).stat().st_size for path in files),'sourceSha256':digest.hexdigest(),'publishEnabled':args.publishing}
    if args.registry:
        request=urllib.request.Request('https://crates.io/api/v1/crates/'+name,headers={'User-Agent':'gpui-pd release preflight (github.com/davehorner/gpui-pd)'})
        try:
            with urllib.request.urlopen(request,timeout=30) as response:data=json.load(response)
            result['registry']={'exists':True,'latest':data['crate']['max_version'],'repository':data['crate']['repository']}
        except urllib.error.HTTPError as error:
            if error.code!=404:raise
            result['registry']={'exists':False,'httpStatus':404}
    report['packages'].append(result)
    print(f"{name} {result['version']}: {len(files)} files, {result['sourceBytes']:,} source bytes; publishEnabled={args.publishing}",flush=True)
if args.emidi:
    emidi=args.emidi.resolve()
    listed={name.replace('\\','/') for name in subprocess.check_output(['cargo','package','--manifest-path',str(emidi/'Cargo.toml'),'--list','--allow-dirty','--offline'],text=True,cwd=ROOT).splitlines()}
    assets=[path.relative_to(emidi).as_posix() for path in (emidi/'puredata').rglob('*') if path.is_file()]
    generated=(emidi/'src/pd/songs.rs').read_text()
    for path in assets:
        assert path in listed,f'e_midi package omits {path}'
        assert f'include_bytes!("../../{path}")' in generated,f'e_midi does not embed {path}'
    report['e_midi']={'local':tomllib.loads((emidi/'Cargo.toml').read_text())['package']['version'],'puredataFilesEmbeddedAndPackaged':len(assets)}
    if args.registry:
        request=urllib.request.Request('https://crates.io/api/v1/crates/e_midi',headers={'User-Agent':'gpui-pd release preflight (github.com/davehorner/gpui-pd)'})
        with urllib.request.urlopen(request,timeout=30) as response:data=json.load(response)
        local=report['e_midi']['local']
        report['e_midi'].update({'latest':data['crate']['max_version'],'localVersionAlreadyPublished':any(v['num']==local for v in data['versions'])})

destination=ROOT/'target/release-preflight.json';destination.parent.mkdir(exist_ok=True)
destination.write_text(json.dumps(report,indent=2)+'\n')
print(destination)
