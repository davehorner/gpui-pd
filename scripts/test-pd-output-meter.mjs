// Compare reported stereo meters with the real Pd worklet's actual PCM output.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {resolve} from 'node:path';
import {pathToFileURL} from 'node:url';
globalThis.sampleRate=48000;globalThis.currentTime=0;
const messages=[];let Processor;
globalThis.AudioWorkletProcessor=class{constructor(){this.port={postMessage:message=>messages.push(message)};}};
globalThis.registerProcessor=(_name,type)=>{Processor=type;};
const assets=process.argv[2]?pathToFileURL(resolve(process.argv[2])+'/'):null;
await import(assets?new URL('pd-editor/web/pd-worklet.js',assets):new URL('../web/pd-worklet.js',import.meta.url));
const wasmModule=await WebAssembly.compile(await readFile(assets?new URL('pd-runtime/engine/pd-engine.wasm',assets):new URL('../web/engine/pd-engine.wasm',import.meta.url)));
const processor=new Processor({processorOptions:{wasmModule}});
for(let i=0;!messages.some(message=>message.type==='ready');i++){
    assert.ok(i<2000,'worklet did not initialize');await new Promise(resolve=>setTimeout(resolve,1));
}
const texts=['osc~ 440','*~ 0.25','*~ 0.125','dac~'];
const nodes=texts.map((text,index)=>({id:index+1,parent:0,index,kind:'obj',text,x:20,y:index*40,fragment:`#X obj 20 ${index*40} ${text};\n`,flags:0,data:null}));
const wires=[{from:1,to:2,inlet:0,outlet:0},{from:1,to:3,inlet:0,outlet:0},{from:2,to:4,inlet:0,outlet:0},{from:3,to:4,inlet:1,outlet:0}];
const source='#N canvas 0 0 600 400 12;\n'+nodes.map(node=>node.fragment).join('')+'#X connect 0 0 1 0;\n#X connect 0 0 2 0;\n#X connect 1 0 3 0;\n#X connect 2 0 3 1;\n';
processor.handle({type:'load',document:{source,nodes,wires,canvases:[{id:0,extra:[]}],restore_arrays:false,replace_document:true}});
let sum=[0,0],peak=[0,0],frames=0,checked=0;
const db=value=>value>0.00001?20*Math.log10(value):-100;
for(let block=0;block<65;block++){
    const output=[new Float32Array(128),new Float32Array(128)];const before=messages.length;
    processor.process([], [output]);globalThis.currentTime+=128/48000;
    for(let channel=0;channel<2;channel++)for(const value of output[channel]){sum[channel]+=value*value;peak[channel]=Math.max(peak[channel],Math.abs(value));}
    frames+=128;
    const report=messages.slice(before).find(message=>message.type==='output-levels');
    if(report){
        for(let channel=0;channel<2;channel++){
            assert.ok(Math.abs(report.rms[channel]-db(Math.sqrt(sum[channel]/frames)))<.001);
            assert.ok(Math.abs(report.peak[channel]-db(peak[channel]))<.001);
        }
        assert.ok(Math.abs(report.rms[0]-report.rms[1]-6.0206)<.01);
        checked++;sum=[0,0];peak=[0,0];frames=0;
    }
}
assert.equal(checked,5);assert.ok(!messages.some(message=>message.type==='error'));
console.log('PASS real Pd worklet: five calibrated stereo RMS/peak windows, 6 dB channel separation');
