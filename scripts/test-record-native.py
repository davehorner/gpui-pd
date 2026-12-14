import importlib.util,json,tempfile,unittest
from pathlib import Path
from types import SimpleNamespace
from unittest.mock import patch,Mock
import native_recording
spec=importlib.util.spec_from_file_location('record_native',Path(__file__).with_name('record-native.py'));record=importlib.util.module_from_spec(spec);spec.loader.exec_module(record)
class NativeRecordingTests(unittest.TestCase):
 def test_paths_refuse_stale_tracks_and_keep_literal_filename(self):
  with tempfile.TemporaryDirectory() as directory,patch.object(native_recording,'ROOT',Path(directory)):
   p=native_recording.outputs('a tour $literal.mp4');self.assertEqual(p['video'].name,'a tour $literal.mp4')
   p['raw_audio'].touch()
   with self.assertRaisesRegex(RuntimeError,'overwrite'):native_recording.outputs('a tour $literal.mp4')
 def test_video_failure_preserves_prompt_and_assist(self):
  with tempfile.TemporaryDirectory() as directory,patch.object(native_recording,'ROOT',Path(directory)):
   paths=native_recording.outputs('failed-video.mp4');command=Mock(return_value=json.dumps({'format':'gpui-pd-assist','version':1}));command.native_pid=1
   recorder=Mock();recorder.stop.side_effect=RuntimeError('mux failed')
   args=SimpleNamespace(prompt='Explain "bang"; $literal',assist=True,fps=30,no_audio=False,timeout=5,replay=None)
   with patch.object(record,'NativeRecorder',return_value=recorder),patch.object(record,'perform_native',return_value={'reply':'done'}):
    with self.assertRaisesRegex(RuntimeError,'mux failed'):record.capture(args,paths,command,('capture','ffmpeg'))
   self.assertEqual(json.loads(paths['timeline'].read_text())['prompt'],args.prompt)
   self.assertEqual(json.loads(paths['metadata'].read_text())['status'],'failed')
 def test_native_no_wait_keeps_raw_assist_and_retimes_video(self):
  with tempfile.TemporaryDirectory() as directory,patch.object(native_recording,'ROOT',Path(directory)):
   paths=native_recording.outputs('cut.mp4',no_wait=True)
   data={'format':'gpui-pd-assist','version':1,'duration_ms':2000,'events':[],'activity':[{'wall_ms':0,'at_ms':0,'kind':'state','data':{'speaking':False}}]}
   calls=[]
   def command(action,arg=''):
    calls.append((action,arg));return json.dumps(data)
   command.native_pid=1
   recorder=Mock();recorder.ready.return_value={'video_started_unix_seconds':10};recorder.stop.return_value={'duration_seconds':2};recorder.process.poll.return_value=0
   args=SimpleNamespace(prompt=None,assist=False,no_wait=True,fps=30,no_audio=True,timeout=5,replay=None,seconds=0)
   with patch.object(record,'NativeRecorder',return_value=recorder),patch.object(record,'export_no_wait',return_value=(dict(data,duration_ms=1000),{'source_duration_seconds':2,'output_duration_seconds':1,'removed_seconds':1})) as export:
    record.capture(args,paths,command,('capture','ffmpeg'))
   self.assertTrue(next(arg['include_model_wait'] for action,arg in calls if action=='assist' and arg.get('action')=='record'))
   self.assertEqual(json.loads(paths['source_timeline'].read_text())['duration_ms'],2000)
   self.assertEqual(json.loads(paths['timeline'].read_text())['duration_ms'],1000)
   self.assertEqual(export.call_args.args[:2],(paths['source_video'],paths['video']))
 def test_native_assistant_uses_ask_instead_of_the_remote_inbox(self):
  calls=[]
  def command(action,arg=''):
   calls.append((action,arg))
   if action=='assistant':return json.dumps({'chat':{'running':False,'status':'Connected with ChatGPT sign-in through Codex','messages':[{'role':'assistant','content':'Tour complete'}]}})
   if action=='speech':return '{"speaking":false}'
   return '{}'
  recorder=Mock();recorder.process.poll.return_value=None
  with patch.object(record.time,'sleep'):result=record.perform_native(command,'Point here',5,recorder)
  self.assertEqual(calls[0],('assistant',{'action':'ask','prompt':'Point here'}))
  self.assertEqual(calls[-1],('assist',{'action':'stop'}));self.assertEqual(result['reply'],'Tour complete')
 def test_plain_capture_does_not_send_assistant_prompt(self):
  with tempfile.TemporaryDirectory() as directory,patch.object(native_recording,'ROOT',Path(directory)):
   paths=native_recording.outputs('plain.mp4');command=Mock();command.native_pid=1
   recorder=Mock();recorder.process.poll.return_value=0;recorder.stop.return_value={'duration_seconds':1}
   args=SimpleNamespace(prompt=None,assist=False,fps=30,no_audio=True,timeout=5,replay=None,seconds=0)
   with patch.object(record,'NativeRecorder',return_value=recorder):record.capture(args,paths,command,('capture','ffmpeg'))
   command.assert_not_called();self.assertEqual(json.loads(paths['metadata'].read_text())['status'],'completed')
if __name__=='__main__':unittest.main()
