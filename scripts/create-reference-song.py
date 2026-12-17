"""Start a fresh, concurrently authored instrumental Group on the native MCP desktop."""
import importlib.util
import json
import time
from pathlib import Path

root=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('mcp',root/'scripts/test-mcp.py')
m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
c=m.Client('http://127.0.0.1:61692/mcp')
def cmd(a,b=''):return c.command('editor',a,b if isinstance(b,str) else json.dumps(b))
def read(a,b=''):return json.loads(cmd(a,b))
out=root/'examples/groups/iron-current'; patches=out/'patches';patches.mkdir(parents=True,exist_ok=True)
roles=['Drums','Bass','Lead','Atmosphere']
workspace=dict(format='gpui-pd-arrangement',version=1,folders=[dict(id=0,context=str(patches))],panes=[],active=1,master_volume=.4,master_muted=False,layout=None)
bases={}
for key,role in enumerate(roles,1):
    identity='iron-current-'+role.lower();source=f'#N canvas 0 0 1100 800 12;\n#X text 30 25 Iron Current - {role} - original instrumental;\n'
    bases[identity]=source
    workspace['panes'].append(dict(key=key,tag=identity,selected=True,gain=1,muted=False,running=False,controls=[],documents=[dict(id=identity,name=role+'.pd',source=source,dirty=False,folder=0,active=True)]))
if read('assistant')['chat']['running']:raise RuntimeError('Assistant already working')
cmd('group',dict(action='import',id='iron-current',name='Iron Current',workspace=workspace,bases=bases,replace=True))
for _ in range(100):
    if not read('session')['restoring']:break
    time.sleep(.1)
settings=read('settings');settings.update(assistant_pointers=4,voice_enabled=True);cmd('settings',settings)
prompt='''Create the original instrumental song Iron Current NOW in the four NEW blank document panes already open: 1 Drums, 2 Bass, 3 Lead, 4 Atmosphere. User explicitly requested multiple agents editing concurrently. You MUST use delegate with all four tasks in ONE call; each independent worker owns its pane. Do not sequentially simulate agents. You coordinate Scratch and Session. Save the resulting Group to examples/groups/iron-current/Group and export examples/groups/iron-current/Iron Current.pd-group.zip (absolute paths under R:/w/gpui-pd). Inspect catalog tests, examples and help first; give workers actual relevant excerpts/ideas since they cannot browse. Do not replace these new docs with existing songs.
Reference video IXRrc9gljB0.mp4 is 341.661 seconds, identified by its supplied title as Nine Inch Nails Where Is Everybody. Audio perception is unavailable in this model: do NOT claim to have heard it. Local RMS analysis shows steady opening through 90s, rising energy100-120s, a larger peak160-210s, thinning270-290s, and a long low-energy tail300-341.661s. Beat envelope candidates are ambiguous (97 or143 BPM); use the user-supplied 144 BPM, Bb minor (3A), 4/4 metadata. Original notes and sounds only, no sampled reference, no copied melody. Instrumental lead replaces the vocal role, as user explicitly chose. Dark abrasive mechanical groove, syncopated distorted bass, expressive narrow melodic lead, filtered metallic/noise atmosphere. This is a full-length composition, not a16second test.
SHARED CONTRACT for all workers: 144BPM in 4/4, sixteenth-note metro104.166667ms; Bb minor (MIDI bass root34; pitch classes Bb C Db Eb F Gb Ab), original pitch sequences. Intro0-20, Verse20-80, Chorus80-120, Verse120-160, larger Chorus160-210, breakdown210-240, final chorus240-275, Outro275-300, fading atmospheric tail300-341.661. All parts receive r gpui-session-play -> visible START reset and start; r gpui-session-stop -> STOP. On start reset counters BEFORE metro. Use delay341661 to stop exactly; cancel old delay on retrigger/STOP. Give each part an overall vline~ amplitude with final fade to zero by341661ms. Nothing should auto-play on load. No global Pd DSP messages. Unique local $0 names, vanilla Pd objects preferred. Keep part gain modest, avoid signal->control connections! Signal outlet must connect only to signal inlet. Each worker creates rich but compact functional voices with rhythmic/melodic variation across sections, at least Verse Chorus Outro visibly labelled. Drums: kick+snare+hat/metal three voices, evolving groove. Bass: distorted filtered syncopated original repeating riff with section changes. Lead: original instrumental motif, restrained verse then wider chorus/octave/phrasing; stereo echoes can live in own chain or Scratch. Atmosphere: slow detuned drone/filtered noise/metal transients, independent dynamics and long outro tail. Each routes stereo dac~1 2 to its document native pair, then Scratch -> Session. Never use dac~3 etc inside part documents. Workers may audio-route own doc to Scratch; coordinator verifies separate actual routes.
Speak through narrate before first edits and while explaining connected functional groups. TEACH how clock/counter/select, pitch, envelopes, filters and signal routing work, point to relevant objects, continue incremental edits and pointer movement WHILE speech plays (default wait:false). No whole-source replacement; animate real edits/wires. Workers inspect own console and levels, audition a few seconds then stop, fix errors. No copied canned placeholders. Coordinator edits generated Scratch with genuinely separate per-part FX and Session with labels/control comments, retaining valid native ports and signal wiring. After all workers complete, inspect all sources and consoles, start all from one Session MasterPlay, measure nonzero levels for all4 and master, stop, save Group and export. Report real evidence and limitations. Do not ask permission for these authorized actions.'''
(out/'creation-prompt.txt').write_text(prompt,encoding='utf-8')
print(cmd('assistant',dict(action='ask',prompt=prompt)),flush=True)

