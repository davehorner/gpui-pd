"""Package pinned upstream Pure Data examples and reference help."""
from pathlib import Path
import argparse,hashlib,json,shutil,subprocess,re
root=Path(__file__).resolve().parent.parent
source=root/'upstream/pure-data'
parser=argparse.ArgumentParser(description=__doc__)
parser.add_argument('--output',type=Path,default=root/'public/library')
args=parser.parse_args()
output=args.output.resolve()
assert source.is_dir(), 'Pinned upstream checkout is required'
revision=(root/'engine/pure-data-revision.txt').read_text(encoding='utf-8').strip()
assert subprocess.check_output(['git','-C',str(source),'rev-parse','HEAD'],text=True).strip()==revision, 'Use the pinned Pure Data revision'
subprocess.run(['git','-C',str(source),'diff','--quiet',revision,'--','doc/5.reference'],check=True)
assert output.is_relative_to(root.resolve()) and output not in (root,root/'public',root/'target'), 'Output must be a generated library directory inside this checkout'
if output.exists():shutil.rmtree(output) # This directory contains generated assets only.
files=[];pack=bytearray()
def asset(file, relative, origin):
    relative=Path(relative).as_posix()
    target=output/'files'/relative
    target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(file,target)
    data=file.read_bytes();files.append({'path':'/pd/'+relative,'url':'files/'+relative,'origin':origin,'sha256':hashlib.sha256(data).hexdigest(),'offset':len(pack),'length':len(data)});pack.extend(data)
for directory in ['doc/3.audio.examples','doc/sound','doc/7.stuff/synth','extra']:
    for file in sorted((source/directory).iterdir()):
        if file.is_file() and not file.name.endswith('-help.pd') and file.suffix.lower() in ['.pd','.txt','.wav','.aiff']:
            asset(file,file.relative_to(source).as_posix(),'pure-data')
output.mkdir(parents=True,exist_ok=True)
shutil.copyfile(source/'LICENSE.txt',output/'LICENSE.txt')
catalog=json.loads((root/'patches/library.json').read_text(encoding='utf-8'))
manifest={'repository':'https://github.com/pure-data/pure-data','revision':revision,'license':'BSD-3-Clause','examples':catalog,'files':files}
for name in ('manifest.json','core-manifest.json'):(output/name).write_text(json.dumps(manifest,indent=2),encoding='utf-8')
for name in ('assets.bin','core-assets.bin'):(output/name).write_bytes(pack)
print(f'Packaged {len(catalog)} core examples and {len(files)} support assets; no help corpus')
