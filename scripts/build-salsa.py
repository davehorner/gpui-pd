"""Compose an original salsa and its vanilla-Pd instruments (stdlib only)."""
from pathlib import Path
import importlib.util
import json
import random

spec = importlib.util.spec_from_file_location('song_builder', Path(__file__).with_name('build-rock-examples.py'))
band = importlib.util.module_from_spec(spec); spec.loader.exec_module(band)
Patch, OUT = band.Patch, band.OUT


def pitched_voice(name, piano=False, bass=False):
    p = Patch(name, 850, 650)
    inp = p.add('inlet', 30, 30)
    unpack = p.add('unpack f f f', 30, 70); p.wire(inp, unpack)
    freq = p.add('mtof', 30, 115); p.wire(unpack, freq)
    if piano:
        harmonic = p.add('* 2', 200, 115); p.wire(freq, harmonic)
        mod = p.add('osc~', 200, 160); p.wire(harmonic, mod)
        trigger = p.add('t b', 390, 115); p.wire(unpack, trigger)
        msg = p.add(r'2.3 0 \, 0 230', 390, 160, 'msg')
        index = p.add('vline~', 390, 200); p.wire(trigger, msg); p.wire(msg, index)
        depth = p.add('*~', 200, 245); p.wire(mod, depth); p.wire(index, depth, inlet=1)
        phase = p.add('phasor~', 30, 160); p.wire(freq, phase)
        sum_ = p.add('+~', 30, 285); p.wire(phase, sum_); p.wire(depth, sum_, inlet=1)
        sound = p.add('cos~', 30, 330); p.wire(sum_, sound)
    else:
        osc = p.add('phasor~', 30, 160); p.wire(freq, osc)
        centered = p.add('-~ 0.5', 30, 200); p.wire(osc, centered)
        saw = p.add('*~ 2', 30, 245); p.wire(centered, saw)
        sound = p.add('lop~ ' + ('950' if bass else '3300'), 30, 330); p.wire(saw, sound)
        if bass:
            sine = p.add('osc~', 200, 160); p.wire(freq, sine)
            weight = p.add('*~ 0.7', 200, 245); p.wire(sine, weight)
            mixed = p.add('+~', 30, 370); p.wire(sound, mixed); p.wire(weight, mixed, inlet=1); sound = mixed
    duration = p.add('max 20', 610, 115); p.wire(unpack, duration, outlet=2)
    contour = r'1 2 \, 0.32 120 2 \, 0 90 \$1' if piano else (r'1 5 \, 0.65 65 5 \, 0 55 \$1' if bass else r'1 12 \, 0.78 65 12 \, 0 65 \$1')
    msg = p.add(contour, 610, 160, 'msg'); env = p.add('vline~', 610, 210)
    p.wire(duration, msg); p.wire(msg, env)
    velocity = p.add('/ 127', 450, 285); p.wire(unpack, velocity, outlet=1)
    volume = p.add('* ' + ('0.20' if piano else ('0.30' if bass else '0.16')), 450, 330); p.wire(velocity, volume)
    amp = p.add('*~', 610, 375); p.wire(env, amp); p.wire(volume, amp, inlet=1)
    final = p.add('*~', 30, 430); p.wire(sound, final); p.wire(amp, final, inlet=1)
    hp = p.add('hip~ 35', 30, 480); p.wire(final, hp)
    out = p.add('outlet~', 30, 530); p.wire(hp, out)
    p.add('Velocity-sensitive ' + ('FM piano' if piano else ('rounded tumbao bass' if bass else 'bright brass')) + ' voice.', 30, 590, 'text')
    p.save(name+'.pd')


def percussion():
    p = Patch('salsa-percussion', 1020, 700)
    inp = p.add('inlet', 30, 25)
    route = p.add('route 3 4 5 6', 30, 65); p.wire(inp, route)
    out = p.add('outlet~', 400, 625)
    for i, (label, length, gain) in enumerate([('conga',145,.34),('timbale',85,.21),('cowbell',75,.15),('clave',24,.24)]):
        x = 30 + i*245
        trigger = p.add('t b l', x, 110); p.wire(route, trigger, outlet=i)
        args = p.add('unpack f f f', x+100, 150); p.wire(trigger, args, outlet=1)
        vel = p.add('/ 127', x+100, 190); p.wire(args, vel, outlet=1)
        msg = p.add(f'1 1 \\, 0 {length} 1', x, 150, 'msg')
        env = p.add('vline~', x, 190); sq = p.add('*~', x, 230)
        p.wire(trigger, msg); p.wire(msg, env); p.wire(env, sq); p.wire(env, sq, inlet=1)
        if label in ('conga','timbale'):
            freq = p.add('mtof', x+100, 270); p.wire(args, freq)
            tone = p.add('osc~', x+100, 315); p.wire(freq, tone)
            noise = p.add('noise~', x, 270)
            filt = p.add('hip~ 2500', x, 315); p.wire(noise, filt)
            mixlevel = p.add('*~ ' + ('0.10' if label=='conga' else '0.65'), x, 350); p.wire(filt, mixlevel)
            sound = p.add('+~', x, 390); p.wire(mixlevel, sound); p.wire(tone, sound, inlet=1)
        elif label == 'cowbell':
            a = p.add('phasor~ 540', x, 270); b = p.add('phasor~ 805', x+100, 270)
            sa = p.add('expr~ ($v1 > 0.5) * 2 - 1', x, 315); sb = p.add('expr~ ($v1 > 0.5) * 2 - 1', x+100, 350)
            p.wire(a, sa); p.wire(b, sb)
            mixed = p.add('+~', x, 390); p.wire(sa, mixed); p.wire(sb, mixed, inlet=1)
            sound = p.add('lop~ 4200', x, 425); p.wire(mixed, sound)
        else:
            sound = p.add('osc~ 1480', x, 390)
        amp = p.add('*~', x, 470); p.wire(sound, amp); p.wire(sq, amp, inlet=1)
        accent = p.add('*~', x, 515); p.wire(amp, accent); p.wire(vel, accent, inlet=1)
        volume = p.add(f'*~ {gain}', x, 560); p.wire(accent, volume); p.wire(volume, out)
    p.save('salsa-percussion.pd')


def compose():
    bpm, beat_ms = 184, 60000/184
    rng = random.Random(230184)
    chords = {'Cm':([60,63,67,70],36),'Fm':([60,65,68,72],41),
              'G7':([59,62,65,67],43),'Ab':([60,63,68,72],32),
              'Bb':([58,62,65,70],34),'Eb':([58,63,67,70],39)}
    sections = [('Intro',['Cm','Fm','G7','Cm']),
                ('Verse',['Cm','Fm','G7','Cm']*3),
                ('Mambo',['Ab','Bb','Eb','G7']*4),
                ('Break',['Cm','Fm','G7','G7']),
                ('Coro',['Cm','Ab','Fm','G7']*3)]
    progression = [c for _, values in sections for c in values]
    events = []
    def add(beat, part, pitch, velocity, duration=.25, human=True):
        time = beat*beat_ms + (rng.uniform(-3,3) if human else 0)
        events.append((max(0,time),part,pitch,max(1,min(127,velocity+rng.randint(-4,4))),max(12,duration*beat_ms)))
    for bar, chord in enumerate(progression):
        tones, root = chords[chord]; base=bar*4
        is_break = 32<=bar<36
        # Two-side: beats 2/3. Three-side: 1, the and of 2, and 4.
        for pulse in ([1,2] if bar%2==0 else [0,1.5,3]): add(base+pulse,6,0,104,human=False)
        for eighth in range(8):
            add(base+eighth*.5,5,0,90 if eighth%2==0 else 55)
            add(base+eighth*.5,3,[62,58,65,58,62,58,55,55][eighth],
                [68,52,101,55,75,58,107,96][eighth])
        if bar%8==7 or is_break:
            for sixteenth in range(8): add(base+2+sixteenth*.25,4,74+(sixteenth%3)*3,76+sixteenth*5)
        else:
            for beat in [.5,1.5,2.5,3.5]: add(base+beat,4,79,55)
        # Piano montuno: alternating voicings, octave answers and anticipations.
        for j, pulse in enumerate([0,.5,1.5,2,2.5,3.5]):
            if is_break and pulse<2: continue
            voicing=[tones[0],tones[2]] if j%2==0 else [tones[1]+12,tones[3]]
            for k,pitch in enumerate(voicing): add(base+pulse+k*.012,1,pitch,90 if j%2 else 78,.29)
        if not is_break:
            next_root=chords[progression[(bar+1)%len(progression)]][1]
            for pulse,pitch,length in [(1.5,root+7,.42),(2.5,root,.65),(3.5,next_root,.7)]:
                add(base+pulse,2,pitch,104,length)
            if bar<4: add(base,2,root,95,.65)
        # Brass call-and-response: short harmonized figures with rests.
        if bar<4 or (bar>=16 and not is_break) or bar%4==3:
            pulses=[0,.75,1.5,3] if bar%2==0 else [.5,1,2.5,3.5]
            if bar%4==2: pulses=[0,1.5]
            for j,pulse in enumerate(pulses):
                melody=tones[[2,1,3,2][j%4]]+12
                add(base+pulse,0,melody,106,.36 if j<3 else .62)
                add(base+pulse+.018,0,tones[j%3]+12,78,.32 if j<3 else .55)
    # Final accented tonic and percussion choke.
    base=len(progression)*4
    for pitch in [60,63,67,72]: add(base,1,pitch,102,1.3)
    for pitch in [72,75,79]: add(base,0,pitch,110,1.1)
    add(base,2,36,110,1.5); add(base,3,55,118); add(base,4,76,112)
    events.sort(); previous=0.; lines=[]
    for time,part,pitch,velocity,duration in events:
        lines.append(f'{max(0,time-previous):.3f} {part} {pitch} {velocity} {duration:.3f};');previous=time
    (OUT/'fuego-salsa-score.txt').write_text('\n'.join(lines)+'\n',encoding='utf-8')
    band.song_patch('fuego-salsa','Fuego en la esquina',bpm,metered=True,style='salsa')
    info={'id':'fuego-salsa','title':'Fuego en la esquina','style':'salsa','bpm':bpm,
          'events':len(events),'durationSeconds':round((previous+2400)/1000,3),'countInBeats':0,
          'metered':True,'source':'Original algorithmically composed score',
          'sections':[{'name':name,'bars':len(values)} for name,values in sections],
          'leadNotes':sum(e[1]==0 for e in events),'rhythmNotes':sum(e[1]==1 for e in events)}
    (OUT/'salsa.json').write_text(json.dumps(info,indent=2)+'\n',encoding='utf-8')
    print(f"{info['title']}: {len(events)} events, {bpm} BPM, {info['durationSeconds']} seconds, stereo RMS/peak")


if __name__=='__main__':
    pitched_voice('salsa-piano',piano=True)
    pitched_voice('salsa-brass')
    pitched_voice('salsa-bass',bass=True)
    percussion()
    compose()
