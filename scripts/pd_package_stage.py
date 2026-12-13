"""Copy exactly Cargo-listed distribution files, with sibling development paths."""
from pathlib import Path
import re,shutil,subprocess
ROOT=Path(__file__).resolve().parent.parent
PACKAGES={'pd-engine-sys':ROOT/'crates/pd-engine-sys','pd-runtime':ROOT/'crates/pd-runtime','gpui-pd':ROOT}
def stage(destination):
    destination=Path(destination)
    for name,source in PACKAGES.items():
        files=subprocess.check_output(['cargo','package','--manifest-path',str(source/'Cargo.toml'),'--list','--allow-dirty','--offline'],text=True,cwd=ROOT).splitlines()
        target=destination/name;target.mkdir(parents=True,exist_ok=True)
        copied=set()
        for relative in files:
            file=source/relative
            if file.is_file():
                output=target/relative;output.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(file,output)
                copied.add(output.resolve())
        manifest=(target/'Cargo.toml').read_text(encoding='utf-8')
        manifest=re.sub(r'\n\[workspace\]\n.*?(?=\n\[)', '\n',manifest,flags=re.S)
        if name=='gpui-pd':
            manifest=manifest.replace('path = "crates/pd-runtime"','path = "../pd-runtime"')
        (target/'Cargo.toml').write_text(manifest)
        # This directory is an owned generated snapshot. Remove only stale files
        # within that exact package, so removed arrangements cannot ship again.
        for stale in target.rglob('*'):
            if stale.is_file() and stale.resolve() not in copied:
                assert stale.resolve().is_relative_to(target.resolve())
                stale.unlink()
    (destination/'Cargo.toml').write_text('[workspace]\nresolver="3"\nmembers='+str(list(PACKAGES)).replace("'",'"')+'\n[profile.dev]\ndebug=0\n')
    shutil.copyfile(ROOT/'Cargo.lock',destination/'Cargo.lock')
