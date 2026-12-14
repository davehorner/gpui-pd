import importlib.util,json,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
spec=importlib.util.spec_from_file_location('player',Path(__file__).with_name('play-assist-android.py'));player=importlib.util.module_from_spec(spec);spec.loader.exec_module(player)
class PlayerTests(unittest.TestCase):
 def test_local_and_recordings_paths_and_validation(self):
  with tempfile.TemporaryDirectory() as directory:
   root=Path(directory);(root/'target/recordings').mkdir(parents=True)
   path=root/'target/recordings/unit-player-path.assist.json';path.write_text(json.dumps({'format':'gpui-pd-assist','version':1,'duration_ms':1000,'events':[]}))
   with patch.object(player.playback,'ROOT',root):self.assertEqual(player.load_assist('unit-player-path.assist.json')[0],path.resolve())
   path.write_text('{}')
   with self.assertRaisesRegex(RuntimeError,'version 1'):player.load_assist(str(path))
 def test_replay_uses_saved_events_and_no_model_request(self):
  calls=[];states=iter([{'playing':True,'animating':False,'position_ms':0}, {'playing':False,'animating':False,'position_ms':1000}])
  def command(action,arg=''):
   calls.append((action,arg))
   if action=='assistant':return '{"requests":[]}'
   if action=='speech':return '{"speaking":false}'
   if action=='assist' and not arg:return json.dumps(next(states))
   return '{}'
  with patch.object(player.time,'sleep'):player.play(command,{'duration_ms':1000},5)
  self.assertEqual([arg for action,arg in calls if action=='assistant'],[{'action':'poll'},{'action':'poll'}])
  self.assertEqual(calls[-1],('assist',{'action':'stop'}))
 def test_early_stop_fails_and_cleans_up(self):
  calls=[]
  def command(action,arg=''):
   calls.append((action,arg))
   return json.dumps({'requests':[]} if action=='assistant' else {'speaking':False} if action=='speech' else {'playing':False,'animating':False,'position_ms':0})
  with self.assertRaisesRegex(RuntimeError,'before completion'):player.play(command,{'duration_ms':1000},5)
  self.assertEqual(calls[-1],('assist',{'action':'stop'}))
if __name__=='__main__':unittest.main()
