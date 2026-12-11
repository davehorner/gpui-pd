"""Original, editable bachata composition; vanilla Pd and Python stdlib only."""
from pathlib import Path
import importlib.util
import json
import random

spec = importlib.util.spec_from_file_location('rock_builder', Path(__file__).with_name('build-rock-examples.py'))
band = importlib.util.module_from_spec(spec)
spec.loader.exec_module(band)
Patch, OUT = band.Patch, band.OUT


def guitar(name, requinto):
    p = Patch(name, 900, 700)
    p.add('block~ 16', 730, 30)
    inp = p.add('inlet', 30, 30)
    unpack = p.add('unpack f f f', 30, 70); p.wire(inp, unpack)
    freq = p.add('mtof', 30, 110); p.wire(unpack, freq)
    delay = p.add('expr 1000 / max(40 \, $f1)', 30, 150); p.wire(freq, delay)
    smooth = p.add('pack f 2', 30, 190); line = p.add('line~', 30, 230)
    p.wire(delay, smooth); p.wire(smooth, line)
    string = p.add(r'vd~ \$0-string', 30, 280); p.wire(line, string)
    damping = p.add('lop~ ' + ('6200' if requinto else '3900'), 30, 325); p.wire(string, damping)
    feedback = p.add('*~ ' + ('0.978' if requinto else '0.957'), 30, 365); p.wire(damping, feedback)
    pick = p.add('t b', 310, 110); p.wire(unpack, pick)
    burst = p.add(r'1 0 \, 0 5', 310, 150, 'msg'); env = p.add('vline~', 310, 190)
    p.wire(pick, burst); p.wire(burst, env)
    noise = p.add('noise~', 450, 150)
    excitation = p.add('*~', 310, 230); p.wire(noise, excitation); p.wire(env, excitation, inlet=1)
    sum_ = p.add('+~', 30, 410); p.wire(feedback, sum_); p.wire(excitation, sum_, inlet=1)
    write = p.add(r'delwrite~ \$0-string 100', 30, 450); p.wire(sum_, write)
    shape = p.add('expr~ tanh($v1 * 6)', 250, 325); p.wire(string, shape)
    duration = p.add('max 30', 610, 110); p.wire(unpack, duration, outlet=2)
    msg = p.add(r'1 2 \, 0.72 55 2 \, 0 65 \$1', 610, 150, 'msg')
    amp = p.add('vline~', 610, 190); p.wire(duration, msg); p.wire(msg, amp)
    velocity = p.add('/ 127', 480, 275); p.wire(unpack, velocity, outlet=1)
    level = p.add('* ' + ('0.32' if requinto else '0.24'), 480, 315); p.wire(velocity, level)
    envelope = p.add('*~', 610, 365); p.wire(amp, envelope); p.wire(level, envelope, inlet=1)
    output = p.add('*~', 250, 450); p.wire(shape, output); p.wire(envelope, output, inlet=1)
    hp = p.add('hip~ 90', 250, 500); p.wire(output, hp)
    out = p.add('outlet~', 250, 550); p.wire(hp, out)
    p.add('Plucked-string guitar: noise excitation / fractional delay / damped feedback.', 30, 620, 'text')
    p.save(name + '.pd')


def percussion():
    p = Patch('bachata-percussion', 1000, 700)
    inp = p.add('inlet', 30, 25)
    route = p.add('route 3 4 5 6', 30, 65); p.wire(inp, route)
    out = p.add('outlet~', 420, 620)
    for i, (name, hz, length, gain) in enumerate([
        ('bongo-low', 185, 135, .30), ('bongo-high', 330, 80, .24),
        ('guira', 0, 32, .19), ('slap', 880, 38, .13),
    ]):
        x = 30 + i * 240
        trigger = p.add('t b l', x, 110); p.wire(route, trigger, outlet=i)
        values = p.add('unpack f f f', x + 100, 150); p.wire(trigger, values, outlet=1)
        velocity = p.add('/ 127', x + 100, 190); p.wire(values, velocity, outlet=1)
        msg = p.add(f'1 1 \\, 0 {length} 1', x, 150, 'msg')
        env = p.add('vline~', x, 190); squared = p.add('*~', x, 235)
        p.wire(trigger, msg); p.wire(msg, env); p.wire(env, squared); p.wire(env, squared, inlet=1)
        noise = p.add('noise~', x, 275)
        filtered = p.add('hip~ ' + ('4300' if name == 'guira' else '1900'), x, 315); p.wire(noise, filtered)
        if hz:
            noise_gain = p.add('*~ 0.17', x, 355); p.wire(filtered, noise_gain)
            pitchmsg = p.add(f'{hz*1.35:.1f} 0 \\, {hz} 22', x + 110, 275, 'msg')
            pitch = p.add('vline~', x + 110, 315); osc = p.add('osc~', x + 110, 355)
            p.wire(trigger, pitchmsg); p.wire(pitchmsg, pitch); p.wire(pitch, osc)
            sound = p.add('+~', x, 400); p.wire(noise_gain, sound); p.wire(osc, sound, inlet=1)
        else:
            sound = p.add('lop~ 10500', x, 400); p.wire(filtered, sound)
        amp = p.add('*~', x, 445); p.wire(sound, amp); p.wire(squared, amp, inlet=1)
        accent = p.add('*~', x, 490); p.wire(amp, accent); p.wire(velocity, accent, inlet=1)
        volume = p.add(f'*~ {gain}', x, 540); p.wire(accent, volume); p.wire(volume, out)
    p.save('bachata-percussion.pd')


def compose():
    bpm, quarter = 128, 60000 / 128
    rng = random.Random(12804)
    events = []
    chords = {
        'Dm': ([62, 65, 69], 38), 'Bb': ([62, 65, 70], 34),
        'F': ([60, 65, 69], 41), 'C': ([60, 64, 67], 36),
        'Gm': ([62, 67, 70], 43), 'A7': ([61, 64, 67], 33),
    }
    sections = [('Intro', ['Dm','Bb','F','C']),
                ('Verse', ['Dm','Gm','A7','Dm'] * 3),
                ('Chorus', ['Bb','C','Dm','A7'] * 2),
                ('Mambo', ['Dm','Bb','C','A7'] * 2)]
    progression = [chord for _, values in sections for chord in values]

    def add(beat, instrument, key, velocity, beats=.25, human=True):
        offset = rng.uniform(-4, 4) if human else 0
        events.append((max(0, beat*quarter+offset), instrument, key,
                       max(1, min(127, velocity+rng.randint(-5,5))), max(12, beats*quarter)))

    for bar, chord in enumerate(progression):
        tones, root = chords[chord]
        base = bar * 4
        # Segunda: short syncopated strums, with a slight rake across strings.
        for j, (beat, vel) in enumerate([(0,74),(.75,93),(1.5,87),(2,75),(2.75,96),(3.5,88)]):
            for k, pitch in enumerate(tones if j % 2 == 0 else tones[::-1]):
                add(base+beat+k*.025, 1, pitch, vel, .24 if j % 2 else .38)
        # Bass anticipations connect each harmony to the next bar.
        for beat, pitch, vel, duration in [(0,root,103,.7),(1.5,root+7,85,.35),
                                           (2.5,root+12,91,.4),(3.25,root+7,83,.3)]:
            add(base+beat, 2, pitch, vel, duration)
        add(base+3.75, 2, chords[progression[(bar+1)%len(progression)]][1], 93, .23)
        # Martillo-inspired bongo conversation and alternating guira scrapes.
        for eighth in range(8):
            beat = base + eighth*.5
            add(beat, 3 if eighth in (3,7) else 4, 0, [88,58,74,104,86,62,80,112][eighth])
            add(beat, 5, 0, 95 if eighth % 2 == 0 else 67)
            add(beat+.25, 5, 0, 48 if eighth % 2 == 0 else 63)
        if bar % 4 == 3:
            for beat in [2.75,3.25,3.75]:
                add(base+beat, 6, 0, 88)
        # Requinto phrases with spaces, answered by higher ornaments in the mambo.
        if bar >= 2:
            high = bar >= 24
            offsets = [0,.5,.75,1.5,2,2.75,3.25] if bar % 2 == 0 else [.25,1,1.75,2.5,3,3.5]
            order = [0,1,2,1,0,2,1] if bar % 4 < 2 else [2,1,0,1,2,0,1]
            for j, beat in enumerate(offsets):
                pitch = tones[order[j]]+12+(12 if high and j in (2,5) else 0)
                duration = .55 if j in (0,len(offsets)-1) else .27
                add(base+beat, 0, pitch, 104 if j % 3 == 0 else 86, duration)
                if high and j == 4:
                    add(base+beat+.125, 0, pitch+2, 72, .16)
    # Final tonic resolves the dominant rather than cutting off mid-pattern.
    for j, pitch in enumerate([62,65,69,74]):
        add(128+j*.035, 1, pitch, 82, 1.5)
    add(128, 2, 38, 99, 1.6); add(128.2, 0, 86, 94, 1.7)
    events.sort()
    previous, lines = 0., []
    for timestamp, instrument, key, velocity, duration in events:
        lines.append(f'{max(0,timestamp-previous):.3f} {instrument} {key} {velocity} {duration:.3f};')
        previous = timestamp
    (OUT/'brisa-bachata-score.txt').write_text('\n'.join(lines)+'\n',encoding='utf-8')
    band.song_patch('brisa-bachata', 'Brisa de medianoche', bpm, metered=True, style='bachata')
    info = {'id':'brisa-bachata','title':'Brisa de medianoche','style':'bachata','bpm':bpm,
            'events':len(events),'durationSeconds':round((previous+2400)/1000,3),'countInBeats':0,
            'source':'Original algorithmically composed score','metered':True,
            'sections':[{'name':name,'bars':len(values)} for name,values in sections],
            'leadNotes':sum(e[1]==0 for e in events),'rhythmNotes':sum(e[1]==1 for e in events)}
    (OUT/'bachata.json').write_text(json.dumps(info,indent=2)+'\n',encoding='utf-8')
    print(f"{info['title']}: {len(events)} events, 128 BPM, {info['durationSeconds']} seconds, stereo RMS/peak")


if __name__ == '__main__':
    guitar('bachata-requinto', True)
    guitar('bachata-segunda', False)
    percussion()
    compose()
