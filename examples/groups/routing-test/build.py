"""Create and verify an editable routing Group in an isolated updated desktop.

Requires --url for a disposable MCP workspace. No model calls or external assets.
"""
import argparse
import importlib.util
import json
import re
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
spec = importlib.util.spec_from_file_location('group_example_mcp', ROOT/'scripts/test-mcp.py')
mcp = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mcp)


class Patch:
    def __init__(self):
        self.nodes, self.wires = [], []

    def add(self, text, x, y, kind='obj'):
        index = len(self.nodes)
        self.nodes.append(f'#X {kind} {x} {y} {text};\n')
        return index

    def wire(self, a, b, outlet=0, inlet=0):
        self.wires.append(f'#X connect {a} {outlet} {b} {inlet};\n')

    def body(self):
        return ''.join(self.nodes+self.wires)


def part(role, note, rhythm, gain):
    p = Patch()
    start = p.add('bng 22 250 50 0 empty empty START 26 10 0 12 #d6e8ff #2466aa #000000', 20, 25)
    stop = p.add('bng 22 250 50 0 empty empty STOP 26 10 0 12 #ffe0d6 #aa4624 #000000', 180, 25)
    play_bus = p.add('r gpui-session-play', 20, 70)
    stop_bus = p.add('r gpui-session-stop', 240, 70)
    begin = p.add('t b b', 20, 110)
    reset = p.add('0', 125, 110, 'msg')
    run = p.add('1', 20, 150, 'msg')
    clock = p.add('metro 250', 20, 190)
    count = p.add('float 0', 20, 230)
    trigger = p.add('t f f f f', 20, 270)
    advance = p.add('+ 1', 155, 230)
    pitch = p.add('expr '+note.replace(',', r'\,'), 260, 150)
    frequency = p.add('mtof', 260, 195)
    oscillator = p.add('osc~', 260, 235)
    pattern = p.add('expr '+rhythm.replace(',', r'\,'), 20, 320)
    hit = p.add('select 1', 20, 365)
    envelope = p.add(f'{gain} 2 \\, 0 140 2', 20, 405, 'msg')
    line = p.add('vline~', 185, 405)
    voice = p.add('*~', 260, 445)
    output = p.add('dac~ 1 2', 260, 490)
    sections = p.add('select 0 24 48 64', 440, 270)
    verse = p.add('symbol Verse', 440, 315, 'msg')
    chorus = p.add('symbol Chorus', 570, 315, 'msg')
    outro = p.add('symbol Outro', 710, 315, 'msg')
    finish = p.add('t b b', 440, 365)
    halt = p.add('0', 440, 405, 'msg')
    stopped = p.add('symbol Stopped', 550, 405, 'msg')
    status = p.add(f'print routing-{role.lower()}', 550, 455)
    p.add(f'{role}: editable vanilla Pd part at 120 BPM', 440, 25, 'text')
    p.add('Verse 0-6 seconds: sparse pattern', 440, 60, 'text')
    p.add('Chorus 6-12 seconds: denser or higher pattern', 440, 90, 'text')
    p.add('Outro 12-16 seconds: resolve then stop', 440, 120, 'text')
    for a, b in [(play_bus,start),(stop_bus,stop),(start,begin),(clock,count),(count,trigger),(advance,count),(pitch,frequency),(frequency,oscillator),(pattern,hit),(hit,envelope),(envelope,line),(oscillator,voice),(voice,output),(stop,finish),(stopped,status)]:
        p.wire(a,b,inlet=1 if a==advance else 0)
    p.wire(begin,reset,outlet=1);p.wire(reset,count,inlet=1);p.wire(reset,line)
    p.wire(begin,run);p.wire(run,clock)
    p.wire(trigger,advance,outlet=3);p.wire(trigger,pitch,outlet=2)
    p.wire(trigger,pattern,outlet=1);p.wire(trigger,sections)
    p.wire(line,voice,inlet=1);p.wire(voice,output,inlet=1)
    for outlet, message in enumerate([verse,chorus,outro]):p.wire(sections,message,outlet=outlet);p.wire(message,status)
    p.wire(sections,finish,outlet=3);p.wire(finish,halt,outlet=1)
    p.wire(halt,clock);p.wire(halt,line);p.wire(finish,stopped)
    return '#N canvas 0 0 1100 580 12;\n'+p.body()


def effects(key):
    p = Patch()
    left, right = p.add('inlet~',20,25), p.add('inlet~',220,25)
    if key in (1,2):
        effect = 'hip~ 60' if key==1 else 'lop~ 350'
        l, r = p.add(effect,20,80), p.add(effect,220,80)
        p.wire(left,l);p.wire(right,r)
        if key==2:
            gl, gr = p.add('*~ 0.65',20,125), p.add('*~ 0.65',220,125)
            p.wire(l,gl);p.wire(r,gr);l,r=gl,gr
        ol, ore = p.add('outlet~',20,210), p.add('outlet~',220,210)
        p.wire(l,ol);p.wire(r,ore)
        p.add('Drums high-pass: edit cutoff' if key==1 else 'Bass low-pass and gain: edit independently',20,260,'text')
    else:
        for inlet, side, x, delay in [(left,'L',20,180),(right,'R',220,260)]:
            write = p.add(r'delwrite~ \$0-routing-melody-'+side+' 800',x,75)
            read = p.add(r'delread~ \$0-routing-melody-'+side+f' {delay}',x,115)
            wet = p.add('*~ 0.3',x,155)
            out = p.add('outlet~',x,210)
            p.wire(inlet,write);p.wire(inlet,out);p.wire(read,wet);p.wire(wet,out)
        p.add('Melody starts DIRECT to Session - enable Scratch to hear these echoes',20,260,'text')
    return p.body()


def build(args):
    folder = args.output.resolve()
    patches = folder/'patches'
    patches.mkdir(parents=True, exist_ok=True)
    sources = {
        'Drums':part('Drums','if($f1<24,33,if($f1<48,36,31))','if($f1<24,$f1%4==0,if($f1<48,$f1%2==0,$f1%8==0))',.04),
        'Bass':part('Bass','if($f1<24,45+7*($f1%8>=4),if($f1<48,45+12*($f1%4==0)+7*($f1%4==2),45-12*($f1>=60)))','if($f1<48,$f1%2==0,$f1%4==0)',.03),
        'Melody':part('Melody','if($f1<24,69+3*($f1%8==2)+7*($f1%8==6),if($f1<48,72+4*($f1%4==2)+7*($f1%4==3),69-12*($f1>=60)))','if($f1<24,$f1%4==2,if($f1<48,$f1%2==1,$f1%8==2))',.02),
    }
    for role, source in sources.items():(patches/(role+'.pd')).write_text(source,encoding='utf-8')
    c = mcp.Client(args.url)
    def cmd(action,value=''):return c.command('editor',action,value if isinstance(value,str) else json.dumps(value))
    def read(action,value=''):return json.loads(cmd(action,value))
    def wait_ready():
        deadline=time.monotonic()+15
        while time.monotonic()<deadline:
            state=read('session')
            if not state['restoring'] and any(d['key']==9000000 for d in state['documents']):return
            time.sleep(.1)
        raise TimeoutError('Group documents did not finish loading')
    workspace=dict(format='gpui-pd-arrangement',version=1,folders=[dict(id=0,context=str(patches))],panes=[],active=1,master_volume=.35,master_muted=False,layout=None)
    bases={}
    for key,(role,source) in enumerate(sources.items(),1):
        identity='routing-test-'+role.lower();bases[identity]=source
        workspace['panes'].append(dict(key=key,tag=identity,selected=True,gain=1,muted=False,running=False,controls=[],documents=[dict(id=identity,name=role+'.pd',source=source,dirty=False,folder=0,active=True)]))
    def install(workspace,bases):
        cmd('group',dict(action='import',id='independent-routing-test',name='Independent Routing Test',workspace=workspace,bases=bases,replace=True));wait_ready()
    install(workspace,bases)
    initial=read('group',dict(action='snapshot'))
    # Give generated Scratch the same small companion directory as the parts.
    workspace=initial['workspace'];workspace['folders']=[dict(id=0,context=str(patches))]
    for pane in workspace['panes']:
        for doc in pane['documents']:doc['folder']=None if pane['key']==9000000 else 0
    install(workspace,initial['bases'])
    cmd('session',dict(action='activate',id='doc:9000001:1'))
    scratch=cmd('source')
    pattern=r'(#N canvas[^\n]* session-insert-(\d+) 0;\n).*?(#X restore[^\n]* pd session-insert-\2;\n)'
    scratch,count=re.subn(pattern,lambda m:m[1]+effects(int(m[2]))+m[3],scratch,flags=re.S)
    assert count==3, 'Expected three generated independent effect chains'
    cmd('source-update',scratch)
    cmd('session',dict(action='activate',id='assistant-session'))
    cmd('source-update',cmd('source')+'#X text 12 520 Editable generated Session: Scratch switches select FX or DIRECT;\n')
    cmd('session',dict(action='connect',document=3,to='session'))
    for role,key in [('Scratch',9000001),('Session',9000000)]:
        identity='doc:9000001:1' if role=='Scratch' else 'assistant-session'
        source=read('session',dict(action='details',id=identity))['source']
        (patches/(role+'.pd')).write_text(source,encoding='utf-8')
    # One full verse/chorus/outro pass, then export stopped and ready to play.
    report=dict(passed=False,peak_dbfs={str(k):-100 for k in range(1,4)})
    try:
        cmd('session',dict(action='control',control='start'))
        deadline=time.monotonic()+17
        while time.monotonic()<deadline:
            for d in read('session')['documents']:
                if str(d['key']) in report['peak_dbfs'] and d.get('levels'):
                    report['peak_dbfs'][str(d['key'])]=max(report['peak_dbfs'][str(d['key'])],*d['levels'][4:6])
            time.sleep(.25)
        for key in range(1,4):
            console=read('session',dict(action='details',id=f'doc:{key}:1'))['console']
            assert not any('error:' in s or 'nonsignal inlet' in s or "couldn't create" in s for s in console),console
            for section in ['Verse','Chorus','Outro','Stopped']:assert any(section in s for s in console),(key,section,console)
            assert report['peak_dbfs'][str(key)]>-80,report
        for identity in ['doc:9000001:1','assistant-session']:
            console=read('session',dict(action='details',id=identity))['console']
            assert not any('error:' in s or 'nonsignal inlet' in s or "couldn't create" in s for s in console),console
        report['passed']=True
    finally:cmd('session',dict(action='control',control='stop'))
    ready=read('group',dict(action='snapshot'))
    expected={d['name']:d['source'] for p in ready['workspace']['panes'] for d in p['documents']}
    for name,source in expected.items():(patches/name).write_text(source,encoding='utf-8')
    destination=folder/'Group'
    archive=folder/'Independent Routing Test.pd-group.zip'
    cmd('group',dict(action='save',path=str(destination)))
    cmd('group',dict(action='export',path=str(archive)))
    manifest=json.loads((destination/'pd-group.json').read_text(encoding='utf-8'))
    documents={d['name']:d for p in manifest['workspace']['panes'] for d in p['documents']}
    assert len(documents)==5
    assert documents['Scratch.pd']['differences'] and documents['Session.pd']['differences'], 'Generated document edits must be preserved as differences'
    cmd('group',dict(action='open',path=str(archive),replace=True));wait_ready()
    reopened=read('group',dict(action='snapshot'))
    restored={d['name']:d['source'] for p in reopened['workspace']['panes'] for d in p['documents']}
    for name,source in expected.items():assert restored[name]==source, name
    assert len(read('group')['instances'])==3, 'Generated documents are not extra musical parts'
    duplicate=read('group',dict(action='duplicate',document='doc:2:1'))['instances'][-1]['key']
    deadline=time.monotonic()+8
    while time.monotonic()<deadline:
        scratch_after=read('session',dict(action='details',id='doc:9000001:1'))['source']
        session_after=read('session',dict(action='details',id='assistant-session'))['source']
        if f'pd session-insert-{duplicate}' in scratch_after and f'gpui-session-{duplicate}-volume' in session_after:break
        time.sleep(.1)
    else:raise AssertionError('New Group part did not acquire Scratch and Session ports')
    assert 'hip~ 60' in scratch_after and 'lop~ 350' in scratch_after and 'delread~' in scratch_after
    assert 'Editable generated Session' in session_after
    for key in range(1,4):cmd('session',dict(action='control',key=key,control='mute',value=1))
    cmd('session',dict(action='control',control='start'))
    try:
        deadline=time.monotonic()+5
        while time.monotonic()<deadline:
            row=next(d for d in read('session')['documents'] if d['key']==duplicate)
            if row.get('levels') and max(row['levels'][4:6])>-80 and max(read('session')['master_levels'][4:6])>-80:break
            time.sleep(.1)
        else:raise AssertionError('New part is not producing audio through its generated route')
    finally:cmd('session',dict(action='control',control='stop'))
    cmd('group',dict(action='open',path=str(destination),replace=True));wait_ready()
    report['dynamic_part_addition_preserved_generated_edits']=True
    report['routes']=read('session',dict(action='routing'))['routes']
    report['editable_generated_documents']=['Scratch.pd','Session.pd']
    report['archive_roundtrip']=True
    (folder/'verification.json').write_text(json.dumps(report,indent=2),encoding='utf-8')
    cmd('session',dict(action='focus',key=9000001))
    print(json.dumps(dict(report,group=str(destination/'pd-group.json'),archive=str(archive))))


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--url',required=True)
    parser.add_argument('--output',type=Path,default=Path(__file__).resolve().parent)
    build(parser.parse_args())
