"""Recording orchestration contracts; actual scrcpy media is tested on a phone."""
import importlib.util
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import Mock, patch

spec = importlib.util.spec_from_file_location('record_android', Path(__file__).with_name('record-android.py'))
record = importlib.util.module_from_spec(spec)
spec.loader.exec_module(record)


class RecordingTests(unittest.TestCase):
    def test_recording_restores_fullscreen_and_speech_on_failure(self):
        calls = []
        def command(action, arg=''):
            calls.append((action, arg))
            return json.dumps({'menu_visible':True,'toolbar_visible': True,'statusbar_visible': False,'dock_visible':True} if action=='chrome' else {'open':True,'selected_panel':'source'} if action=='dock' else {'enabled': False})
        with patch.object(record.time, 'sleep'):
            with self.assertRaisesRegex(RuntimeError, 'failed'):
                with record.recording_display(command, True, True):
                    raise RuntimeError('failed')
        self.assertIn(('fullscreen', True), calls)
        self.assertIn(('chrome', {'menu_visible':False,'toolbar_visible':False,'statusbar_visible':False,'dock_visible':False}), calls)
        self.assertEqual(calls[-4:], [('speech', {'enabled': False}), ('fullscreen', False), ('dock', {'open':True,'panel':'source'}), ('chrome', {'menu_visible':True,'toolbar_visible':True,'statusbar_visible':False,'dock_visible':True})])

    def test_recording_preserves_closed_dock(self):
        calls=[]
        def command(action,arg=''):
            calls.append((action,arg))
            return json.dumps({'menu_visible':False,'toolbar_visible':False,'statusbar_visible':False,'dock_visible':True} if action=='chrome' else {'open':False,'selected_panel':'source'})
        with patch.object(record.time,'sleep'):
            with record.recording_display(command,False,False):
                self.assertIn(('chrome',{'menu_visible':False,'toolbar_visible':False,'statusbar_visible':False,'dock_visible':False}),calls)
        self.assertEqual(calls[-2],('dock',{'open':False,'panel':'source'}))
        self.assertFalse(calls[-1][1]['menu_visible'])

    def test_output_paths_preserve_names_and_refuse_overwrite(self):
        with tempfile.TemporaryDirectory() as temporary, patch.object(record, 'ROOT', Path(temporary)):
            paths = record.paths('a tour')
            self.assertEqual(paths['video'], Path(temporary) / 'target/recordings/a tour.mp4')
            paths['video'].touch()
            with self.assertRaisesRegex(RuntimeError, 'overwrite'):
                record.paths('a tour.mp4')
            with self.assertRaisesRegex(RuntimeError, '.mp4'):
                record.paths('tour.mkv')

    def test_prompt_is_literal_and_own_request_waits_for_narration(self):
        prompt = 'Explain "trigger"; $HOME $(literal), and do not edit'
        calls = []
        spoken = iter([True, False])
        def command(action, arg=''):
            calls.append((action, arg))
            if action == 'assistant':
                return json.dumps({'requests': [{'id': 8, 'status': 'answered'}]})
            if action == 'speech':
                return json.dumps({'speaking': next(spoken)})
            return '{}'
        recorder = Mock()
        recorder.process.poll.return_value = None
        with patch.object(record.time, 'sleep'):
            self.assertEqual(record.perform(command, prompt, 5, recorder), 8)
        self.assertEqual(calls[0], ('assistant', {'action': 'send', 'prompt': prompt}))
        self.assertEqual(sum(action == 'speech' for action, _ in calls), 2)
        self.assertEqual(calls[-1], ('assist', {'action': 'stop'}))

    def test_timeout_stops_the_assistant_and_timeline(self):
        calls = []
        def command(action, arg=''):
            calls.append((action, arg))
            return json.dumps({'requests': [{'id': 1, 'status': 'waiting'}]})
        with patch.object(record.time, 'monotonic', side_effect=[0, 2]):
            with self.assertRaisesRegex(RuntimeError, 'exceeded'):
                record.perform(command, 'A tour', 1, Mock())
        self.assertEqual(calls[-2:], [('assistant-stop', ''), ('assist', {'action': 'stop'})])


if __name__ == '__main__':
    unittest.main()
