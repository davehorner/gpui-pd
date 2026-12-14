import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace
from assist_video import activity_ranges,audible_ranges,merge_ranges,time_map,compact_recording,export_no_wait

class EditTests(unittest.TestCase):
 def test_motion_and_speech_keep_activity_during_thinking(self):
  r={'activity':[{'wall_ms':2000,'kind':'state','data':{'speaking':True,'model_waiting':True}}, {'wall_ms':4000,'kind':'state','data':{'speaking':False}}, *[{'wall_ms':t,'kind':'event','data':{'action':'user-pointer','argument':json.dumps({'x':x,'y':1})}} for t,x in [(6000,1),(10000,1),(12000,2)]]]}
  spans=merge_ranges(activity_ranges(r,0,20),20)
  self.assertTrue(any(a<=3<=b for a,b in spans))
  self.assertTrue(any(a<=6<=b for a,b in spans))
  self.assertFalse(any(a<=10<=b for a,b in spans))
  self.assertTrue(any(a<=12<=b for a,b in spans))
 def test_retime_preserves_raw_and_event_order(self):
  raw={'events':[{'at_ms':2000},{'at_ms':8000}], 'activity':[{'wall_ms':8000,'at_ms':8000}],'duration_ms':10000}
  result=compact_recording(raw,[[0,3],[7,10]],0,{})
  self.assertEqual([e['at_ms'] for e in result['events']],[2000,4000])
  self.assertEqual(raw['events'][1]['at_ms'],8000)
  self.assertEqual(result['activity'][0]['wall_ms'],8000)
  self.assertEqual(result['duration_ms'],6000)
 def test_typing_and_scrolling_are_kept_without_pointer_motion(self):
  r={'activity':[{'wall_ms':7000,'kind':'input','data':{'kind':'keyboard'}},{'wall_ms':11000,'kind':'input','data':{'kind':'scroll'}}]}
  spans=merge_ranges(activity_ranges(r,0,20),20)
  self.assertTrue(any(a<=7<=b for a,b in spans));self.assertTrue(any(a<=11<=b for a,b in spans));self.assertFalse(any(a<=4<=b for a,b in spans))
 def test_audio_activity_ignores_short_loopback_spikes(self):
  log='silence_start: 0\nsilence_end: 3\nsilence_start: 3.001\nsilence_end: 7\nsilence_start: 7.2\nsilence_end: 9.999\n'
  with patch('assist_video.subprocess.run',return_value=SimpleNamespace(stderr=log)):
   spans=audible_ranges('video.mp4',10,True)
  self.assertEqual(spans,[[6.8,7.5]])
 def test_merge_and_map(self):
  self.assertEqual(merge_ranges([[-1,1],[2,3],[8,15]],10),[[0,3],[8,10]])
  self.assertEqual(time_map(6,[[0,3],[8,10]]),3)
  self.assertEqual(time_map(9,[[0,3],[8,10]]),4)

if __name__=='__main__':unittest.main()
