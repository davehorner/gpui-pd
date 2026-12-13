"""Regression checks for source inventory addressing, escaping and candidate counts."""
import importlib.util
from pathlib import Path
import unittest
import tempfile

spec=importlib.util.spec_from_file_location('inventory',Path(__file__).with_name('help-inventory.py'))
inventory=importlib.util.module_from_spec(spec)
spec.loader.exec_module(inventory)
spec=importlib.util.spec_from_file_location('dependencies',Path(__file__).with_name('help-dependencies.py'))
dependencies=importlib.util.module_from_spec(spec)
spec.loader.exec_module(dependencies)

class InventoryTests(unittest.TestCase):
    def test_escaped_records_and_nested_canvas_indices(self):
        result=inventory.inventory(r'''#N canvas 0 0 400 300 12;
#X declare -path else;
#X text 10 10 note with \; escaped semicolon;
#N canvas 0 0 100 100 child 0;
#X obj 10 10 else/knob 50 0 1;
#X array wave 10 float 3;
#X restore 10 50 pd child;
#X msg 10 80 42;
#X connect 2 0 1 0;
''')
        self.assertEqual(result['node_count'],5)
        self.assertEqual(result['interactive_control_count'],2)
        self.assertEqual(result['array_count'],1)
        self.assertEqual(result['controls'][0]['path'],[1])
        self.assertEqual(result['controls'][0]['index'],0)
        self.assertEqual(result['controls'][1]['index'],2)
        self.assertEqual(result['connection_count'],1)

    def test_decoration_and_signal_objects_are_not_clickable(self):
        result=inventory.inventory('#N canvas 0 0 400 300 12;#X obj 0 0 cnv 15 100 20;#X obj 0 30 vu 15 120;#X obj 0 60 osc~;')
        self.assertEqual(result['object_count'],3)
        self.assertEqual(result['interactive_control_count'],0)

    def test_files_include_abstraction_closure_but_not_comments_or_output_errors(self):
        with tempfile.TemporaryDirectory() as folder:
            root=Path(folder)
            (root/'voice.pd').write_text('#N canvas 0 0 100 100 12;#X msg 0 0 read nested.wav;',encoding='utf-8')
            (root/'present.wav').write_bytes(b'fixture')
            patch=root/'help.pd'
            patch.write_text(r'''#N canvas 0 0 400 300 12;
#X text 0 0 example-that-is-not-loaded.wav;
#X obj 0 20 voice;
#X msg 0 40 open present.wav;
#X msg 0 60 open present.wav;
#X msg 0 80 write recorded.wav;
#X msg 0 100 read \$1;
#X obj 0 120 openpanel;
''',encoding='utf-8')
            result=dependencies.scan(patch,root,inventory.records)
            self.assertEqual(result['file_count'],3) # voice.pd, present.wav, nested.wav
            self.assertEqual(result['missing_file_count'],1)
            self.assertEqual(result['unbundled_file_count'],2)
            self.assertEqual(result['output_file_count'],1)
            self.assertEqual(result['dynamic_reference_count'],1)
            self.assertEqual(result['dialog_count'],1)
            self.assertFalse(any('not-loaded' in f['reference'] for f in result['files']))
            self.assertFalse(next(f for f in result['files'] if f['reference']=='nested.wav')['direct'])

if __name__=='__main__':unittest.main()
