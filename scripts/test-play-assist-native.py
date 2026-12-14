import importlib.util,tempfile,unittest
from pathlib import Path
from unittest.mock import patch
spec=importlib.util.spec_from_file_location('native_player',Path(__file__).with_name('play-assist-native.py'));player=importlib.util.module_from_spec(spec);spec.loader.exec_module(player)
class NativePlayerTests(unittest.TestCase):
 def test_standalone_does_not_require_a_shell_app(self):
  self.assertIsNone(player.shell_app(standalone=True))
 def test_explicit_app_requires_shell_manifest(self):
  with tempfile.TemporaryDirectory() as directory:
   with self.assertRaisesRegex(RuntimeError,'gpui-shell.json'):player.shell_app(directory)
   (Path(directory)/'gpui-shell.json').write_text('{}')
   self.assertEqual(player.shell_app(directory),Path(directory).resolve())
 def test_default_uses_companion_app_when_available(self):
  with tempfile.TemporaryDirectory() as directory:
   root=Path(directory)/'gpui-pd';app=root.parent/'gpui-pd-chord-bank/app'
   with patch.object(player,'ROOT',root):
    self.assertIsNone(player.shell_app())
    app.mkdir(parents=True);(app/'gpui-shell.json').write_text('{}')
    self.assertEqual(player.shell_app(),app)
if __name__=='__main__':unittest.main()
