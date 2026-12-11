"""Package only the pinned upstream Pure Data examples."""
from pathlib import Path
import hashlib,json,shutil
root=Path(__file__).resolve().parent.parent
source=root/'upstream/pure-data'
output=root/'public/library'
assert source.is_dir(), 'Pinned upstream checkout is required'
assert output.resolve()==(root/'public/library').resolve()
if output.exists():shutil.rmtree(output) # This directory contains generated assets only.
files=[];pack=bytearray()
def asset(file, relative, origin):
    target=output/'files'/relative
    target.parent.mkdir(parents=True,exist_ok=True);shutil.copyfile(file,target)
    data=file.read_bytes();files.append({'path':'/pd/'+relative,'url':'files/'+relative,'origin':origin,'sha256':hashlib.sha256(data).hexdigest(),'offset':len(pack),'length':len(data)});pack.extend(data)
for directory in ['doc/3.audio.examples','doc/sound','doc/7.stuff/synth','extra']:
    for file in sorted((source/directory).iterdir()):
        if file.is_file() and file.suffix.lower() in ['.pd','.txt','.wav','.aiff']:
            asset(file,file.relative_to(source).as_posix(),'pure-data')
output.mkdir(parents=True,exist_ok=True)
shutil.copyfile(source/'LICENSE.txt',output/'LICENSE.txt')
catalog=json.loads((root/'patches/library.json').read_text(encoding='utf-8'))
manifest={'repository':'https://github.com/pure-data/pure-data','revision':(root/'engine/pure-data-revision.txt').read_text(encoding='utf-8').strip(),'license':'BSD-3-Clause','examples':catalog,'files':files}
(output/'manifest.json').write_text(json.dumps(manifest,indent=2),encoding='utf-8')
(output/'assets.bin').write_bytes(pack)
print(f'Packaged {len(catalog)} music examples and {len(files)} support assets')
