import {test} from 'node:test';
import assert from 'node:assert/strict';
import {AuditionAudio,classifyAudition,takeHelpResults} from '../web/help-audition.js';

test('stereo PCM WAV and raw signal evidence preserve finite samples',()=>{
  const capture=new AuditionAudio(48000,1);capture.push(.25,NaN);capture.push(0,0);
  const result=capture.finish(),view=new DataView(result.wav);
  assert.equal(new TextDecoder().decode(new Uint8Array(result.wav,0,4)),'RIFF');
  assert.equal(view.getUint16(22,true),2);assert.equal(view.getUint32(24,true),48000);
  assert.equal(view.getUint32(40,true),8);assert.equal(result.audio.nonfinite_samples,1);
  assert.equal(result.audio.frames,2);assert.ok(result.audio.first_signal_ms>0);
});
test('completed silence is measured, interrupted silence stays unknown, errors fail',()=>{
  const report={completed:true,console_error_count:0,console_dropped:0,audio:{frames:48000,first_signal_ms:null,nonfinite_samples:0}};
  classifyAudition(report);assert.equal(report.sound_behavior,'no_sound_observed');assert.equal(report.status,'pass');
  report.completed=false;classifyAudition(report);assert.equal(report.sound_behavior,'unknown');assert.equal(report.status,'incomplete');
  report.audio.first_signal_ms=200;report.interactions=[{at_unix_ms:100}];report.console_error_count=1;
  classifyAudition(report);assert.equal(report.sound_behavior,'after_interaction');assert.equal(report.status,'fail');
});
test('WASM snippet and host module instances share the result delivery queue',async()=>{
  takeHelpResults();
  const second=await import('../web/help-audition.js?snippet-copy');
  globalThis.__gpuiPdHelpResults.pending.push({id:'test'});
  assert.deepEqual(JSON.parse(second.takeHelpResults()),[{id:'test'}]);
  assert.deepEqual(JSON.parse(takeHelpResults()),[]);
});
