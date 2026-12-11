import {test} from 'node:test';
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
const source=await readFile(new URL('../vendor/1-visible-dave/crates/viewer/src/qr_ui/pairing-storage.js',import.meta.url),'utf8');
let revision=0;
const load=()=>import('data:text/javascript;base64,'+Buffer.from(source+'\n//'+revision++).toString('base64'));
const host='https://dave.thehorners.com/1-visible-dave/?music#music='+encodeURIComponent('ws://192.168.1.10:7448/?token=test')+'&native='+encodeURIComponent('tcp/192.168.1.10:7447');
test('received QR remains available while the app runs and retains both transports',async()=>{
    globalThis.location=new URL('http://localhost:8083/?demo=');
    const api=await load();api.rememberQrPairing(host);
    assert.equal(api.qrBrowserLink(),host);
    const pairing=new URL(api.qrBrowserLink());
    assert.equal(new URLSearchParams(pairing.hash.slice(1)).get('native'),'tcp/192.168.1.10:7447');
});
test('joining persists the original host, strips obsolete Wi-Fi fields and keeps page settings',async()=>{
    globalThis.location=new URL('http://localhost:8083/?demo=#view=brain&wifi_password=old');
    globalThis.history={replaceState:(_s,_t,url)=>{globalThis.location=new URL(url,location.href);}};
    const api=await load();api.useQrBrowserPairing(host+'&wifi_password=secret');
    assert.equal(new URLSearchParams(location.hash.slice(1)).get('view'),'brain');
    assert.ok(!location.href.includes('wifi'));
    location=new URL('http://localhost:8083/');
    assert.equal(api.qrBrowserLink(),host);
});
test('an explicit incoming pairing takes precedence over a previously saved host',async()=>{
    location=new URL('http://localhost:8083/#music='+encodeURIComponent('ws://192.168.1.20:7448/?token=new'));
    assert.equal((await load()).qrBrowserLink(),location.href);
});
test('no disk storage is needed for reopening and relaying during the current visit',async()=>{
    globalThis.localStorage={getItem(){throw new Error('blocked');},setItem(){throw new Error('blocked');}};
    location=new URL('http://localhost:8083/');
    const api=await load();api.rememberQrPairing(host);assert.equal(api.qrBrowserLink(),host);
});
