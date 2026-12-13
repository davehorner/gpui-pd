"""Static inventory of original Pd files; does not expand external abstractions."""
from collections import Counter
import re

CONTROLS = {'bng', 'tgl', 'hsl', 'vsl', 'hradio', 'vradio', 'nbx',
            'knob', 'button', 'popmenu', 'keyboard', 'numbox~', 'range.hsl', 'range.vsl'}

def records(source):
    start, escaped = 0, False
    for i, char in enumerate(source):
        if char == ';' and not escaped:
            yield source[start:i].strip()
            start = i + 1
        escaped = char == '\\' and not escaped

def inventory(source):
    counts, classes, kinds, controls = Counter(), Counter(), Counter(), []
    stack = []
    for record in records(source):
        a = re.findall(r'(?:\\.|[^\s])+', record)
        if a[:2] == ['#N', 'canvas']:
            path = stack[-1]['path'] + [stack[-1]['index']] if stack else []
            stack.append({'path': path, 'index': 0})
            counts['canvas_count'] += 1
            counts['max_depth'] = max(counts['max_depth'], len(stack)-1)
            continue
        if a[:2] == ['#X', 'restore']:
            if len(stack) > 1:
                stack.pop()
            counts['subpatch_count'] += 1
        if len(a) < 2 or a[0] != '#X' or not stack:
            continue
        kind = a[1]
        if kind == 'connect':
            counts['connection_count'] += 1
        if kind not in {'obj', 'msg', 'text', 'floatatom', 'symbolatom', 'listbox', 'restore', 'array', 'scalar'}:
            continue
        index = stack[-1]['index']
        stack[-1]['index'] += 1
        counts['node_count'] += 1
        kinds[kind] += 1
        cls = a[4] if kind == 'obj' and len(a) > 4 else kind
        if kind == 'obj':
            counts['object_count'] += 1
            classes[cls] += 1
        if kind == 'array' or (kind == 'obj' and cls == 'array' and len(a)>5 and a[5]=='define'):
            counts['array_count'] += 1
        if kind == 'text':
            counts['comment_count'] += 1
        bare = cls.removeprefix('else/').removeprefix('cyclone/')
        if kind in {'msg', 'floatatom', 'symbolatom', 'listbox'} or (kind == 'obj' and bare in CONTROLS):
            counts['interactive_control_count'] += 1
            controls.append({'path': stack[-1]['path'], 'index': index, 'kind': kind,
                             'class': cls, 'text': ' '.join(a[4:]),
                             'interaction': 'bang' if kind == 'msg' or bare == 'bng' else 'value'})
    fields = ('node_count', 'object_count', 'comment_count', 'connection_count', 'array_count',
              'canvas_count', 'subpatch_count', 'max_depth', 'interactive_control_count')
    return {'scope': 'Static source including nested subpatches; external abstractions are not expanded. Candidates are not verified working controls.',
            **{key: counts[key] for key in fields}, 'by_kind': dict(sorted(kinds.items())),
            'by_class': dict(sorted(classes.items())), 'controls': controls}
