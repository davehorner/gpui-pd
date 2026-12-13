"""Ensure Back to Help restores the persistent card-list viewport."""
import argparse,importlib.util,json,time
from pathlib import Path
spec=importlib.util.spec_from_file_location('mcp',Path(__file__).with_name('test-mcp.py'))
mcp=importlib.util.module_from_spec(spec);spec.loader.exec_module(mcp)
p=argparse.ArgumentParser(description=__doc__);p.add_argument('--url',required=True);args=p.parse_args()
client=mcp.Client(args.url)
help=lambda action='state',**kw:json.loads(client.command('help','help',json.dumps({'action':action,**kw})))
help('back');help('filter',query='',library='All',sound='all',status='all',audition='all',controls='all',console='all',interaction='all',files='all')
help('scroll',y=1200);time.sleep(.3)
before=help()['catalog_scroll'];assert before[1]<-500,before
help('duration',seconds=300);help('open',id='else-help-nlist.delete-help.pd')
deadline=time.monotonic()+10
while help()['loading']:
    assert time.monotonic()<deadline
    time.sleep(.05)
help('pause');help('back');time.sleep(.3)
after=help()['catalog_scroll'];assert abs(before[1]-after[1])<1,(before,after)
print(f'PASS Back restores card viewport: {before} -> {after}')
# Leave the corrected header available for visual inspection.
help('open',id='else-help-nlist.delete-help.pd')
while help()['loading']:
    assert time.monotonic()<deadline
    time.sleep(.05)
help('pause')
