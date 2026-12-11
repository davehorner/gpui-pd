"""Turn the bundled e_midi scores into editable vanilla-Pd rock arrangements.

Uses only Python's standard library. Original MIDI files remain unchanged.
"""
from pathlib import Path
from collections import defaultdict, deque
import bisect
import hashlib
import json
import struct

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'vendor/1-visible-dave/vendor/e-midi/e_midi/puredata'
SONGS = [
    ('entertainer', 'The Entertainer', '0-song-entertainer.mid', 138),
    ('maple', 'Maple Leaf Rag', '1-song-maple.mid', 148),
    ('winners', 'The Easy Winners', '2-song-winners.mid', 132),
]


def vlq(data, pos):
    value = 0
    for _ in range(4):
        byte = data[pos]
        pos += 1
        value = (value << 7) | (byte & 127)
        if byte < 128:
            return value, pos
    raise ValueError('Invalid MIDI variable-length quantity')


def midi(path):
    data = path.read_bytes()
    assert data[:4] == b'MThd'
    header_len = int.from_bytes(data[4:8], 'big')
    fmt, tracks, ppq = struct.unpack('>HHH', data[8:14])
    assert fmt in (0, 1) and 0 < ppq < 32768
    pos = 8 + header_len
    events, names = [], {}
    for track in range(tracks):
        assert data[pos:pos+4] == b'MTrk'
        length = int.from_bytes(data[pos+4:pos+8], 'big')
        buf = data[pos+8:pos+8+length]
        pos += 8 + length
        i = tick = running = 0
        while i < len(buf):
            delta, i = vlq(buf, i)
            tick += delta
            status = buf[i]
            if status < 128:
                assert running
                status = running
            else:
                i += 1
            if status == 255:
                kind = buf[i]
                count, i = vlq(buf, i + 1)
                payload = buf[i:i+count]
                i += count
                if kind == 3:
                    names[track] = payload.decode('latin1')
                elif kind == 81:
                    events.append((tick, track, 'tempo', int.from_bytes(payload, 'big')))
                running = 0
            elif status in (240, 247):
                count, i = vlq(buf, i)
                i += count
                running = 0
            else:
                running = status
                kind, channel = status >> 4, status & 15
                count = 1 if kind in (12, 13) else 2
                payload = buf[i:i+count]
                i += count
                if kind in (8, 9):
                    key, velocity = payload
                    events.append((tick, track, 'on' if kind == 9 and velocity else 'off', channel, key, velocity))
                elif kind == 11 and payload[0] == 64:
                    events.append((tick, track, 'pedal', channel, payload[1] >= 64))
    events.sort(key=lambda e: (e[0], e[1]))
    active, held, pedal = defaultdict(deque), defaultdict(list), defaultdict(bool)
    notes, tempos = [], [(0, 500000)]

    def finish(start, end):
        begin, part, key, velocity = start
        notes.append((begin, max(begin + 1, end), part, key, velocity))

    for event in events:
        tick, track, kind, *args = event
        if kind == 'tempo':
            tempos.append((tick, args[0]))
        elif kind == 'on':
            channel, key, velocity = args
            active[track, channel, key].append((tick, track, key, velocity))
        elif kind == 'off':
            channel, key, _ = args
            queue = active[track, channel, key]
            if queue:
                note = queue.popleft()
                if pedal[track, channel]:
                    held[track, channel].append(note)
                else:
                    finish(note, tick)
        elif kind == 'pedal':
            channel, down = args
            pedal[track, channel] = down
            if not down:
                for note in held.pop((track, channel), []):
                    finish(note, tick)
    last = max(e[0] for e in events)
    for queue in [*active.values(), *held.values()]:
        for note in queue:
            finish(note, last)
    # A single global tempo map is shared by all tracks, including accompaniment.
    tempo_map = dict(tempos)
    ticks = sorted(tempo_map)
    elapsed = [0.]
    for a, b in zip(ticks, ticks[1:]):
        elapsed.append(elapsed[-1] + (b-a) * tempo_map[a] / ppq / 1000)

    def milliseconds(tick):
        i = bisect.bisect_right(ticks, tick) - 1
        return elapsed[i] + (tick-ticks[i]) * tempo_map[ticks[i]] / ppq / 1000

    return sorted(notes), names, ppq, tempo_map[0], milliseconds


class Patch:
    def __init__(self, title, width=1050, height=700):
        self.lines = [f'#N canvas 40 40 {width} {height} 12;']
        self.count = 0
        self.wires = []

    def add(self, text, x, y, kind='obj'):
        index = self.count
        self.count += 1
        self.lines.append(f'#X {kind} {x} {y} {text};')
        return index

    def wire(self, a, b, outlet=0, inlet=0):
        self.wires.append(f'#X connect {a} {outlet} {b} {inlet};')

    def child(self, name, patch, x, y):
        self.lines.extend(patch.source().splitlines())
        self.lines.append(f'#X restore {x} {y} pd {name};')
        self.count += 1
        return self.count - 1

    def source(self):
        return '\n'.join(self.lines + self.wires) + '\n'

    def save(self, name):
        (OUT / name).write_text(self.source(), encoding='utf-8')


def voice(name, mode):
    p = Patch(name, 760, 590)
    inp = p.add('inlet', 30, 30)
    unpack = p.add('unpack f f f', 30, 70)
    p.wire(inp, unpack)
    freq = p.add('mtof', 30, 110)
    p.wire(unpack, freq)
    osc = p.add('osc~', 30, 155)
    p.wire(freq, osc)
    overtone = p.add('* 2.003' if mode == 'lead' else '* 2', 150, 110)
    harmonic = p.add('osc~', 150, 155)
    gain = p.add('*~ 0.38' if mode == 'lead' else '*~ 0.3', 150, 195)
    p.wire(freq, overtone); p.wire(overtone, harmonic); p.wire(harmonic, gain)
    mix = p.add('+~', 30, 235)
    p.wire(osc, mix); p.wire(gain, mix, inlet=1)
    if mode != 'bass':
        third = p.add('* 3.001', 300, 110)
        osc3 = p.add('osc~', 300, 155)
        gain3 = p.add('*~ 0.17', 300, 195)
        mix3 = p.add('+~', 30, 275)
        p.wire(freq, third); p.wire(third, osc3); p.wire(osc3, gain3)
        p.wire(mix, mix3); p.wire(gain3, mix3, inlet=1)
        mix = mix3
    drive = p.add('expr~ tanh($v1 * ' + ('2.8)' if mode == 'rhythm' else '1.6)'), 30, 315)
    p.wire(mix, drive)
    filt = p.add('lop~ ' + {'lead': '5200', 'rhythm': '2700', 'bass': '1100'}[mode], 30, 350)
    p.wire(drive, filt)
    duration = p.add('max 18', 480, 110)
    envmsg = p.add(r'1 3 \, 0.62 60 3 \, 0 65 \$1', 480, 155, 'msg')
    env = p.add('vline~', 480, 195)
    p.wire(unpack, duration, outlet=2); p.wire(duration, envmsg); p.wire(envmsg, env)
    velocity = p.add('/ 127', 390, 235)
    scale = p.add('* ' + {'lead': '0.16', 'rhythm': '0.105', 'bass': '0.30'}[mode], 390, 275)
    amp = p.add('*~', 480, 315)
    p.wire(unpack, velocity, outlet=1); p.wire(velocity, scale)
    p.wire(env, amp); p.wire(scale, amp, inlet=1)
    final = p.add('*~', 30, 400)
    p.wire(filt, final); p.wire(amp, final, inlet=1)
    outlet = p.add('outlet~', 30, 455); p.wire(final, outlet)
    p.add('Native Pd harmonic guitar / bass voice - velocity and note-length envelopes.', 30, 520, 'text')
    p.save(name + '.pd')


def drums():
    p = Patch('drums', 900, 650)
    inp = p.add('inlet', 30, 25)
    route = p.add('route 3 4 5 6', 30, 65); p.wire(inp, route)
    out = p.add('outlet~', 400, 560)
    for i, (name, length, level, cutoff) in enumerate([
        ('kick', 190, .8, 0), ('snare', 125, .42, 1500),
        ('hat', 42, .13, 7500), ('crash', 850, .19, 4200),
    ]):
        x = 30 + i * 210
        trigger = p.add('t b l', x, 110); p.wire(route, trigger, outlet=i)
        velocity = p.add('unpack f f f', x + 80, 150)
        normalize = p.add('/ 127', x + 80, 190)
        p.wire(trigger, velocity, outlet=1); p.wire(velocity, normalize, outlet=1)
        msg = p.add(f'1 1 \\, 0 {length} 1', x, 150, 'msg')
        env = p.add('vline~', x, 190)
        square = p.add('*~', x, 230)
        p.wire(trigger, msg); p.wire(msg, env); p.wire(env, square); p.wire(env, square, inlet=1)
        if name == 'kick':
            fm = p.add(r'155 0 \, 45 85', x, 280, 'msg')
            pitch = p.add('vline~', x, 320); osc = p.add('osc~', x, 360)
            p.wire(trigger, fm); p.wire(fm, pitch); p.wire(pitch, osc)
        else:
            noise = p.add('noise~', x, 280)
            osc = p.add(f'hip~ {cutoff}', x, 320); p.wire(noise, osc)
            if name == 'snare':
                tone = p.add('osc~ 185', x + 85, 360)
                tg = p.add('*~ 0.35', x + 85, 400); p.wire(tone, tg)
                mix = p.add('+~', x, 400); p.wire(osc, mix); p.wire(tg, mix, inlet=1); osc = mix
        amp = p.add('*~', x, 445); p.wire(osc, amp); p.wire(square, amp, inlet=1)
        accent = p.add('*~', x, 480); p.wire(amp, accent); p.wire(normalize, accent, inlet=1)
        gain = p.add(f'*~ {level}', x, 520); p.wire(accent, gain); p.wire(gain, out)
    p.save('rock-drums.pd')


def arrangement(slug, title, filename, bpm, metered=False):
    source = OUT / 'sources' / filename
    notes, names, ppq, tempo, ms = midi(source)
    speed = (60000 / bpm) / (tempo / 1000)
    upper = next(track for track, name in names.items() if name.startswith('up:'))
    lower = next(track for track, name in names.items() if name.startswith('down:'))
    start = min(n[0] for n in notes)
    end = max(n[1] for n in notes)
    countin = 0.
    at = lambda tick: countin + (ms(tick) - ms(start)) * speed
    events = []
    for begin, finish, track, key, velocity in notes:
        if track in (upper, lower):
            events.append((at(begin), 0 if track == upper else 1, key, velocity,
                           max(25, (ms(finish) - ms(begin)) * speed * .86)))
    lower_notes = [n for n in notes if n[2] == lower]
    # Add bass at each eighth-note group from the actual lowest accompaniment note.
    groups = defaultdict(list)
    for note in lower_notes:
        groups[int((note[0]-start) / (ppq / 2))].append(note)
    for group in groups.values():
        begin, finish, _, key, velocity = min(group, key=lambda n: n[3])
        while key > 47:
            key -= 12
        while key < 28:
            key += 12
        events.append((at(begin), 2, key, min(120, velocity + 15),
                       max(55, min(60000 / bpm * .8, (ms(finish)-ms(begin))*speed))))
    # Straight eighth hats, heavy backbeat, extra kicks and an eight-bar fill.
    for eighth in range(0, int((end-start) / (ppq/2)) + 1):
        tick = start + eighth * ppq / 2
        timestamp = at(tick) if eighth >= 0 else (eighth + 8) * 30000 / bpm
        events.append((timestamp, 5, 0, 100 if eighth % 2 == 0 else 72, 0))
        if eighth % 8 in (0, 3, 4):
            events.append((timestamp, 3, 0, 110, 0))
        if eighth % 8 in (2, 6):
            events.append((timestamp, 4, 0, 110, 0))
        if eighth >= 0 and eighth % 64 in (60, 61, 62, 63):
            events.append((timestamp + 15000 / bpm, 4, 0, 90, 0))
        if eighth > 0 and eighth % 32 == 0:
            events.append((timestamp, 6, 0, 100, 0))
    events.sort()
    # text sequence -w 1 consumes the first column as a millisecond wait.
    previous = 0.
    lines = []
    for timestamp, instrument, key, velocity, duration in events:
        lines.append(f'{max(0, timestamp-previous):.3f} {instrument} {key} {velocity} {duration:.3f};')
        previous = timestamp
    (OUT / f'{slug}-score.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8')

    song_patch(slug, title, bpm, metered)
    return {'id': slug, 'title': title, 'bpm': bpm, 'source': 'sources/' + filename,
            'sha256': hashlib.sha256(source.read_bytes()).hexdigest(), 'sourceNotes': len(notes),
            'leadNotes': sum(n[2] == upper for n in notes), 'rhythmNotes': sum(n[2] == lower for n in notes),
            'events': len(events), 'durationSeconds': round((previous + 1200)/1000, 3), 'countInBeats': 0,
            'metered': metered}


def song_patch(slug, title, bpm, metered=False, style='rock'):
    p = Patch(title)
    original = style in ('bachata', 'salsa')
    stage = '-stage' in slug
    p.add(title + (f' - {style.upper()} / RMS + PEAK' if original else (' - STAGE II / RMS + PEAK' if stage else ' - ROCK BAND / RMS + PEAK')), 30, 22, 'text')
    subtitle = f'Original salsa - {bpm} BPM - piano / brass / tumbao / percussion' if style == 'salsa' else (f'Original bachata - {bpm} BPM - requinto / segunda / bass / bongo / guira' if style == 'bachata' else f'Scott Joplin / e_midi score - {bpm} BPM - starts at transport zero')
    p.add(subtitle, 30, 48, 'text')
    play = p.add(r'bng 28 250 50 0 empty empty PLAY/restart 36 14 0 12 #fcfcfc #000000 #000000', 30, 85)
    stop = p.add(r'bng 28 250 50 0 empty empty STOP 36 14 0 12 #fcfcfc #000000 #000000', 260, 85)
    ps = p.add(r's \$0-play', 30, 130); ss = p.add(r's \$0-stop', 260, 130)
    p.wire(play, ps); p.wire(stop, ss)
    tempo_control = p.add(r'hsl 150 20 0.65 1.35 0 0 empty empty Tempo_x 0 -10 0 12 #dfdfdf #000000 #000000 7450 1', 510, 90)
    ts = p.add(r's \$0-tempo', 510, 130); p.wire(tempo_control, ts)
    if metered:
        for side, x in [('L', 920), ('R', 1000)]:
            p.add(r'vu 22 160 \$0-vu-' + side + f' {side} -1 -12 0 11 #202020 #000000 1 0', x, 90)
    sequencer = Patch('score-player', 850, 600)
    load = sequencer.add('loadbang', 30, 30)
    read = sequencer.add(f'read {slug}-score.txt', 30, 75, 'msg')
    text = sequencer.add(r'text define \$0-score', 30, 115)
    sequencer.wire(load, read); sequencer.wire(read, text)
    rp = sequencer.add(r'r \$0-play', 320, 30)
    restart = sequencer.add(r'line 0 \, auto', 320, 75, 'msg')
    seq = sequencer.add(r'text sequence \$0-score -w 1', 320, 200)
    sequencer.wire(rp, restart); sequencer.wire(restart, seq)
    rs = sequencer.add(r'r \$0-stop', 600, 30)
    sm = sequencer.add('stop', 600, 75, 'msg'); sequencer.wire(rs, sm); sequencer.wire(sm, seq)
    rt = sequencer.add(r'r \$0-tempo', 320, 115)
    tm = sequencer.add(r'tempo \$1 permsec', 320, 155, 'msg'); sequencer.wire(rt, tm); sequencer.wire(tm, seq)
    send = sequencer.add(r's \$0-events', 320, 250); sequencer.wire(seq, send)
    done = sequencer.add(r'bng 20 250 50 0 empty empty Finished 26 10 0 10 #fcfcfc #000000 #000000', 650, 250)
    sequencer.wire(seq, done, outlet=2)
    sequencer.add('Original composed score / 48 bars / intro - verse - mambo - break - coro.' if style == 'salsa' else ('Original composed score / 32 bars / intro - verse - chorus - mambo.' if style == 'bachata' else 'Score waits are integrated from the original MIDI tempo map.'), 30, 330, 'text')
    sequencer.add('PLAY rewinds. STOP cancels scheduling. Tempo changes are live.', 30, 365, 'text')
    p.child('score-player', sequencer, 30, 260)
    band = Patch('band', 1000, 740)
    receive = band.add(r'r \$0-events', 30, 235)
    route = band.add('route 0 1 2', 30, 275); band.wire(receive, route)
    bus = []
    instruments = {
        'bachata': [('bachata-requinto', 12, 'Requinto'), ('bachata-segunda', 12, 'Segunda'), ('rock-bass', 6, 'Bass')],
        'salsa': [('salsa-brass', 12, 'Brass'), ('salsa-piano', 16, 'Piano'), ('salsa-bass', 6, 'Bass')],
        'rock': [('rock-lead', 12, 'Lead'), ('rock-rhythm', 12, 'Rhythm'), ('rock-bass', 6, 'Bass')],
    }
    for i, (name, voices, label) in enumerate(instruments[style]):
        x = 30 + i * 220
        prefix = band.add('list prepend next', x, 320); trim = band.add('list trim', x, 355)
        clone = band.add(f'clone {name} {voices}', x, 395)
        band.wire(route, prefix, outlet=i); band.wire(prefix, trim); band.wire(trim, clone)
        bus.append((clone, x, label))
    drum = band.add({'bachata':'bachata-percussion','salsa':'salsa-percussion','rock':'rock-drums'}[style], 710, 395); band.wire(route, drum, outlet=3); bus.append((drum, 710, 'Percussion' if style == 'salsa' else 'Drums'))
    sliders = []
    for i, (node, x, label) in enumerate(bus):
        control = band.add(r'r \$0-mix-' + label.lower(), x, 450)
        slider = p.add(f'hsl 145 20 0 1.5 0 {int(metered)} empty empty {label} 0 -10 0 12 #dfdfdf #000000 #000000 9600 1', x, 180)
        send = p.add(r's \$0-mix-' + label.lower(), x, 220)
        p.wire(slider, send)
        sliders.append(slider)
        pack = band.add('pack f 15', x, 490); ramp = band.add('line~', x, 525)
        gain = band.add('*~', x, 565); band.wire(node, gain); band.wire(control, pack); band.wire(pack, ramp); band.wire(ramp, gain, inlet=1)
        for side, pan in [('L', [1., .5, .8, .7][i]), ('R', [.6, 1., .8, .7][i])]:
            if stage and i in (0, 1) and pan < 1:
                pan = .35
            weighted = band.add(f'*~ {pan}', x + (0 if side == 'L' else 95), 610)
            throw = band.add(r'throw~ \$0-' + side, x + (0 if side == 'L' else 95), 650)
            band.wire(gain, weighted); band.wire(weighted, throw)
    p.child('band', band, 350, 260)
    if not metered:
        gain_init = p.add('loadbang', 930, 180)
        gain_default = p.add('1', 930, 220, 'msg'); p.wire(gain_init, gain_default)
        for slider in sliders:
            p.wire(gain_default, slider)
    mix = Patch('stereo-amp', 800, 650)
    master = mix.add(r'r \$0-master', 550, 30)
    mute_in = mix.add(r'r \$0-mute', 550, 155)
    mute_gate = mix.add('== 0', 550, 195)
    mute_pack = mix.add('pack f 10', 550, 235)
    mute_line = mix.add('line~', 550, 275)
    mix.wire(mute_in,mute_gate);mix.wire(mute_gate,mute_pack);mix.wire(mute_pack,mute_line)
    pack = mix.add('pack f 20', 550, 70); ramp = mix.add('line~', 550, 110)
    mix.wire(master, pack); mix.wire(pack, ramp)
    dac = mix.add('dac~', 280, 540)
    for side, x in [('L', 30), ('R', 300)]:
        catch = mix.add(r'catch~ \$0-' + side, x, 30)
        hp = mix.add('hip~ 35', x, 75); mix.wire(catch, hp)
        drive = mix.add('expr~ tanh($v1 * ' + ('1.45' if style == 'salsa' else ('1.15' if style == 'bachata' else ('1.9' if stage else '1.65'))) + ') * 0.85', x, 125); mix.wire(hp, drive)
        write = mix.add(r'delwrite~ \$0-echo-' + side + ' 400', x, 175); mix.wire(drive, write)
        delay = mix.add(r'delread~ \$0-echo-' + side + (' 157' if side == 'L' else ' 233'), x, 220)
        low = mix.add('lop~ 2600', x, 260); mix.wire(delay, low)
        wet = mix.add('*~ 0.13', x, 300); mix.wire(low, wet)
        add = mix.add('+~', x, 340); mix.wire(drive, add); mix.wire(wet, add, inlet=1)
        volume = mix.add('*~', x, 390); mix.wire(add, volume); mix.wire(ramp, volume, inlet=1)
        muted = mix.add('*~', x, 420);mix.wire(volume,muted);mix.wire(mute_line,muted,inlet=1)
        limit = mix.add('clip~ -0.92 0.92', x, 460); mix.wire(muted, limit)
        mix.wire(limit, dac, inlet=0 if side == 'L' else 1)
        if metered:
            # The peak detector follows Pd's own vu-help patch (500 ms decay).
            meter = Patch('meter-' + side, 690, 520)
            signal = meter.add('inlet~', 30, 30)
            rms = meter.add('env~ 2048 2048', 30, 85)
            trigger = meter.add('t f b', 30, 130)
            db = meter.add('- 100', 30, 175)
            send = meter.add(r's \$0-vu-' + side, 30, 220)
            meter.wire(signal, rms); meter.wire(rms, trigger); meter.wire(trigger, db); meter.wire(db, send)
            absolute = meter.add('abs~', 300, 85)
            slop = meter.add('slop~ 0 0 0 0 1e+09', 300, 130)
            snapshot = meter.add('snapshot~', 300, 175)
            peakdb = meter.add('rmstodb', 300, 220)
            offset = meter.add('- 100', 300, 265)
            peakmsg = meter.add(r'ft1 \$1', 300, 310, 'msg')
            peak_send = meter.add(r's \$0-vu-' + side, 300, 355)
            meter.wire(signal, absolute); meter.wire(absolute, slop); meter.wire(slop, snapshot)
            meter.wire(trigger, snapshot, outlet=1); meter.wire(snapshot, peakdb)
            meter.wire(peakdb, offset); meter.wire(offset, peakmsg); meter.wire(peakmsg, peak_send)
            init = meter.add('loadbang', 530, 30)
            decay = meter.add('2', 530, 85, 'msg'); meter.wire(init, decay); meter.wire(decay, slop, inlet=3)
            meter.add('Post-master RMS and decaying sample peak in dBFS - not true-peak.', 30, 425, 'text')
            detector = mix.child('meter-' + side, meter, x, 495)
            mix.wire(limit, detector)
    mix.add('Stereo guitar placement / short room echo / soft saturation / master limiter.', 30, 590, 'text')
    p.child('stereo-amp', mix, 710, 260)
    mute = p.add(r'tgl 20 1 empty empty Mute 26 10 0 11 #fcfcfc #000000 #000000 0 1', 760, 25)
    mute_send = p.add(r's \$0-mute', 850, 25);p.wire(mute,mute_send)
    volume = p.add(f'hsl 145 20 0 1 0 {int(metered)} empty empty Master 0 -10 0 12 #dfdfdf #000000 #000000 9360 1', 760, 90)
    vs = p.add(r's \$0-master', 760, 130); p.wire(volume, vs)
    if not metered:
        init = p.add('loadbang', 930, 85)
        default = p.add('0.65', 930, 130, 'msg'); p.wire(init, default); p.wire(default, volume)
    p.save(slug + ('.pd' if original else '-rock.pd'))



if __name__ == '__main__':
    OUT.mkdir(parents=True, exist_ok=True)
    for mode in ['lead', 'rhythm', 'bass']:
        voice('rock-' + mode, mode)
    drums()
    info = []
    for (slug, title, filename, _), bpm in zip(SONGS, [144, 156, 140]):
        info.append(arrangement(slug + '-stage', title, filename, bpm, metered=True))
    (OUT / 'arrangements.json').write_text(json.dumps(info, indent=2) + '\n', encoding='utf-8')
    for song in info:
        print(f"{song['title']}: {song['sourceNotes']} original notes, {song['events']} band events, {song['bpm']} BPM, {song['durationSeconds']} seconds")
