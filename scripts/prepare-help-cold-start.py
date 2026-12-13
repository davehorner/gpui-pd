"""Create an isolated desktop shell fixture with an empty help cache."""
from datetime import datetime,timezone
import json
from pathlib import Path
import uuid
import shutil

root=Path(__file__).resolve().parent.parent
run=root/'target'/('help-cold-start-'+uuid.uuid4().hex[:12])
cache=run/'cache';app=run/'app'
cache.mkdir(parents=True);app.mkdir()
source=(root/'scripts/help-browser/main.js').read_text(encoding='utf-8')
source=source.replace("import {mountLibrary}","import {mountLibrary,dispatch}")
needle="help_startup:'random'}),'[]');"
assert needle in source
source=source.replace(needle,needle+"for(const id of ['pd-help-osc~-help.pd','else-help-above-help.pd','cyclone-help-accum-help.pd'])dispatch('help','example',id);")
(app/'main.js').write_text(source,encoding='utf-8')
(app/'gpui-shell.json').write_text((root/'scripts/help-browser/gpui-shell.json').read_text(encoding='utf-8'),encoding='utf-8')
shutil.copytree(root/'scripts/help-browser/icons',app/'icons')
record={'run':str(run),'cache':str(cache),'app':str(app),'initial_files':list(cache.iterdir()),'prepared_utc':datetime.now(timezone.utc).isoformat()}
(root/'target/help-cold-start-last.json').write_text(json.dumps(record,indent=2)+'\n',encoding='utf-8')
print(json.dumps(record,indent=2))
