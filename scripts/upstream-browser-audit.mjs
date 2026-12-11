import * as host from './web/editor-host.js';
const fixtures=await(await fetch('fixtures.json')).json();let current,events=[],running=false;
host.attachEditor({editor_canvas_focused:()=>false,editor_command(command,value){
    if(command==='live-document')return JSON.stringify(current.document);
    if(command==='title')return current.example.path.split('/').at(-1);
    if(command==='event')events.push(value);
    return '';
}});
const sleep=ms=>new Promise(resolve=>setTimeout(resolve,ms));
const assert=(value,message)=>{if(!value)throw Error(message);};
const until=async fn=>{for(let i=0;i<150;i++){if(fn())return;await sleep(50);}throw Error('Timed out waiting for audio');};
const readings=()=>Array.from(host.readEditorLevels());
setInterval(()=>{const levels=readings();document.querySelector('#left').value=Math.max(0,levels[2]+100);document.querySelector('#right').value=Math.max(0,levels[3]+100);},50);
document.querySelector('#run').onclick=async()=>{
    if(running)return;running=true;document.querySelector('#run').disabled=true;const results=[];
    try{
        for(const fixture of fixtures){
            current=fixture;events=[];host.setEditorActive(true);host.setEditorMute(false);host.setEditorVolume(.75);
            document.querySelector('#status').textContent=`Playing ${current.example.title}`;
            pdHost.dispatch('example',current.example.id);await until(()=>events.includes('DSP on'));
            await until(()=>{const v=readings();return v[0]===1&&v[2]>-85&&v[3]>-85;});const before=readings();
            host.setEditorVolume(.25);await sleep(100);const low=readings();assert(low[6]===.25,'25% volume');
            host.setEditorMute(true);await sleep(100);const muted=readings();assert(muted[0]===1&&muted[1]===1&&muted.slice(2,6).every(v=>v===-100),'mute keeps DSP running and silences stereo meters');
            host.setEditorVolume(.75);const changed=readings();assert(changed[1]===1&&changed[6]===.75&&changed[2]===-100,'volume while muted');
            host.setEditorMute(false);events=[];pdHost.dispatch('play-example','');await until(()=>events.includes('DSP on'));await until(()=>readings()[2]>-85&&readings()[3]>-85);const restored=readings();
            host.setEditorActive(false);await until(()=>readings()[0]===0);const hidden=readings();assert(hidden.slice(2,6).every(v=>v===-100),'hidden editor silence');
            host.setEditorActive(true);await sleep(100);assert(readings()[0]===0,'returning to editor must not restart audition');
            events=[];pdHost.dispatch('play-example','');await until(()=>events.includes('DSP on'));await until(()=>readings()[2]>-85&&readings()[3]>-85);
            results.push({id:current.example.id,before,low,muted,changed,restored,hidden,resumed:readings()});
            document.querySelector('#results').textContent=results.map(r=>`PASS ${r.id}: stereo meters, volume, mute/unmute, hide/return and replay`).join('\n');
        }
        document.querySelector('#status').textContent=`PASS ${results.length}/${fixtures.length} upstream examples`;
        document.body.dataset.result='passed';
    }catch(error){document.querySelector('#status').textContent=`FAIL ${current?.example.id}: ${error.message}`;document.body.dataset.result='failed';console.error(error);}
    finally{host.setEditorActive(false);document.querySelector('#results').textContent+='\n\n'+JSON.stringify(results,null,2);running=false;}
};
