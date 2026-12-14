import assert from 'node:assert/strict';
import test from 'node:test';
import {screenshotOptions,screenshotCrop} from '../web/screenshot.js';
test('screenshot options restrict captures to the editor and bound image size',()=>{assert.deepEqual(screenshotOptions(),{target:'canvas',maxWidth:1600});assert.deepEqual(screenshotOptions('{"target":"window","max_width":800}'),{target:'window',maxWidth:800});for(const v of [{target:'desktop'},{max_width:0},{max_width:2049},{path:'file.png'}])assert.throws(()=>screenshotOptions(v));});
test('visible canvas crop applies device pixel scale and excludes the dock',()=>{const view={origin:[220,130],viewport:[580,200]};assert.deepEqual(screenshotCrop([1600,1200],[800,600],view,'canvas'),[440,260,1160,400]);assert.deepEqual(screenshotCrop([1600,1200],[800,600],view,'window'),[0,0,1600,1200]);assert.throws(()=>screenshotCrop([100,100],[100,100],{origin:[0,100],viewport:[100,0]},'canvas'));});
