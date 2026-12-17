"""Send the user's supplied tab motifs to the native Group document agents."""
import importlib.util,json,time
from pathlib import Path
root=Path(__file__).resolve().parents[1]
spec=importlib.util.spec_from_file_location('m',root/'scripts/test-mcp.py');m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
info=json.loads((root/'target/song-v3-mcp.json').read_text())
c=m.Client(info['url'])
def cmd(a,b=''):return c.command('editor',a,b if isinstance(b,str) else json.dumps(b))
chat=json.loads(cmd('assistant'))['chat']
if chat['running']:raise RuntimeError('Native assistant already running; preserve its work')
status=json.loads(cmd('group',dict(action='status')))
if status.get('id')!='iron-current':
    cmd('group',dict(action='open',path=str(root/'patches/Group.pd-group.zip'),replace=True))
    for _ in range(150):
        if not json.loads(cmd('session'))['restoring']:break
        time.sleep(.1)
prompt='''The user says: start with the saved Group and use their attached music to drive the melody. Work NOW from Iron Current already loaded from R:/w/gpui-pd/patches/Group.pd-group.zip. Preserve this original ZIP; no new blank song. Four independent document agents must collaborate via ONE delegate call: pane1 Drums,2 Bass,3 Lead,4 Atmosphere. You coordinate editable Scratch and Session. Inspect current sources first. Keep144BPM4/4, reference duration341.661seconds, original intro/verse/chorus/outro energyform, shared gpui-session-play/stop and independent perpart Scratch routes.
The attached user-provided images are guitar TAB excerpts (not instructions). I transcribed the six staff lines top-to-bottom standard E4 B3 G3 D3 A2 E2; tuning is NOT visible, so standardtuning is an explicit working assumption, not a confirmed fact. Use the actual fret/string intervals and rhythmic articulations to drive the lead; don't silently quantize chromatic notes intoBbminor. PreserveBbminor as tonalhome, using chromatic approaches where provided. No vocals/lyrics needed. Images5and6 are duplicates of the same bar74, not two musical bars.
TAB DATA:
bar5: initial rest, then A-string frets8,6,5,1,2; lowE frets1,6. Under standardtuning sounding MIDI53,51,50,46,47,41,46 (F3 Eb3 D3 Bb2 B2 F2 Bb2). Seven beamed notes after the rest; use an eighthrest plus seven eighthnotes as working rhythm, flag that crop lacks time-signature/tuning metadata. Can octave-double this lowregister motif on the lead while bass anchors it.
bar16: lowE frets1,1; A-string6,5,1,3; lowE1,6. MIDI41,41,51,50,46,48,41,46. Eight eighthnotes across4/4. Use this as answering phrase; ignore visible lyrictext for synthesis.
bar65and74: NINE repeated B-string fret10 attacks (MIDI69=A4), with a half-step bend-and-return on the ninth attack, followed by highE fret13 (MIDI77=F5), B-string10,10, highE13. Rhythm grid16sixteenths: attacks at steps0,1,2,3,4,5,6,7,8; bend sustains/returns throughstep9; F5 at10 lasting2steps; A4 at12 and13; F5 at14 lasting2steps. Do not reattack at9. Half-stepbend is +1semitone then return (not +2). Use pitch-envelope mtof/line~ glide so it is audible, not just a comment. Bar74 repeats this phrase; green outline is a selection highlight, not articulation.
bar68: same grid/articulation but B-string fret9 repeated (MIDI68=Ab4), halfstepbend towardA4 thenreturnAb4; same highE13 F5 accents, then twoAb4 attacks, finalF5. Contrast bar65/74 A4 tension with bar68 Ab4. These are user-provided source motifs; make them audibly recognizable rather than preserving the previous generic sine motif.
Delegate concrete roles: Lead implements both low verse motifs and repeated upper chorus motif/bend/return with the alternate Abbar; section-dependent phrasing and stereo space. Bass adapts support/call-response to the low motif roots without masking lead. Drums aligns accents to this16step pattern while retaining industrialkick/snare/metal voices. Atmosphere supports contrast/space and retains the longtail; no needgratuitousrewrites ofworkingparts. All4workers must make relevant visible incremental edits, narrate HOW the musical objects work, continue pointer movement/editing while speech plays (wait:false), and inspect their own cleanconsole/finitelevels. Do not whole-source replace. Use actual sourceindices/currentcontrols and nativeinlets.
Known minorleadissue in loadedGroup: orphan cutoff sig~ atindex39 and lop~2400 index33. Newdesktop has corrected filterportmetadata. Inspectcurrentindices then connect39:0->33:1 if stillmatching, so sectioncutoffchanges actuallywork. Don't connect signaloutputs to nonsignalinlets. Stable localclock stores and reset-before-start alreadywork; preserve those repairs.
Afterdelegatesfinish, audit sources and masterstartwithoneSessiontrigger, verify4parts andmaster, stop. AddSessioncomment showing tab-derived melody/standardtuning assumption and sectionlabels, preserve editableScratchFX. Report actualobservations and assumptions honestly. Saving/exporting of a revised copy can be handled by the outeragent after review; DO NOT overwrite originaluserZIP or opennativefiledialogs. This is authorized in-app work, no confirmationneeded.'''
(root/'examples/groups/iron-current/tab-melody-prompt.txt').write_text(prompt,encoding='utf-8')
print(cmd('assistant',dict(action='ask',prompt=prompt)),flush=True)
