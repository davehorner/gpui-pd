import assert from 'node:assert/strict';
import {Worker} from 'node:worker_threads';
import {writeFile,mkdir} from 'node:fs/promises';
import {pathToFileURL} from 'node:url';
import {resolve} from 'node:path';
await mkdir('target',{recursive:true});
const workerFile=resolve('target/node-speech-worker.mjs');
await writeFile(workerFile,`import {parentPort} from 'node:worker_threads';globalThis.self={postMessage:(data,transfer)=>parentPort.postMessage(data,transfer)};await import(${JSON.stringify(pathToFileURL(resolve('web/speech-worker.js')).href)});parentPort.on('message',data=>self.onmessage({data}));`);
const active=new Set();let maximum=0,ready;
const together=new Promise(r=>ready=r);
class AudioContext {
 state='running';async resume(){}
 createBuffer(_channels,count,rate){return {count,rate,copyToChannel(data){assert.ok(data.some(v=>Math.abs(v)>.01),'synthesis must produce audible PCM');}};}
 createBufferSource(){const source={connect(){},disconnect(){},stop(){active.delete(source);},start(){active.add(source);maximum=Math.max(maximum,active.size);if(active.size>=2)ready();}};return source;}
}
class WebWorker {
 constructor(){this.worker=new Worker(workerFile);this.worker.on('message',data=>this.onmessage?.({data}));this.worker.on('error',error=>this.onerror?.({message:error.message}));}
 postMessage(data){this.worker.postMessage(data);}terminate(){this.worker.terminate();}
}
globalThis.AudioContext=AudioContext;globalThis.Worker=WebWorker;
const {createChannel,stopAll}=await import(pathToFileURL(resolve('web/document-speech.js')));
const a=createChannel('A',0),b=createChannel('B',1);
await Promise.all([a.speak('The first document explains its oscillator while the second document is speaking.',1),b.speak('The second document explains its filter with a different independent voice.',1)]);
await Promise.race([together,new Promise((_,reject)=>setTimeout(()=>reject(Error('Concurrent PCM playback did not start')),20000))]);
assert.equal(a.state.speaking,true);assert.equal(b.state.speaking,true);assert.equal(maximum,2);a.stop();assert.equal(b.state.speaking,true);assert.equal(active.size,1);stopAll();assert.equal(active.size,0);assert.equal(b.state.speaking,false);
await a.speak('Cancel while the voice worker is still initializing.',4);a.stop();await new Promise(r=>setTimeout(r,300));assert.equal(active.size,0,'a cancelled synthesis must never start late');
a.dispose();b.dispose();console.log('Real Flite WASM generated audible PCM in two workers; independent audio sinks overlapped; per-channel and global Stop passed; late cancellation passed.');process.exit(0);
