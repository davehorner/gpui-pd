//! One audio clock: document outputs -> Scratch stereo insert -> Session -> device.
use super::*;
use std::collections::BTreeMap;
const CHANNELS:usize=pd_runtime::native::AUDIO_CHANNELS;
type Block = [[f32; CHANNELS]; 64];
pub(super) struct Device { pub rate: u32, _stop: mpsc::Sender<()> }
pub(super) struct Graph {
    pub nodes: BTreeMap<u64, std::sync::Weak<Mutex<State>>>,
    pub master: f32,
    pub routes:Vec<crate::session_document::AudioRoute>,
    pub muted: bool,
    pub levels:[f32;4],
    pub running:bool,
    sum:[f64;2],peak:[f32;2],frames:u32,pub rate:u32,
    block: [[f32;2];64],
    cursor: usize,
}
impl Default for Graph {
    fn default() -> Self { Self { nodes: BTreeMap::new(), routes:vec![],master: 1., muted: false, levels:[-100.;4],running:false,sum:[0.;2],peak:[0.;2],frames:0,rate:48000,block: [[0.;2];64], cursor: 64 } }
}
fn render(state: &mut State, input: &Block) -> Block {
    let mut block = if state.running { state.engine.render_audio_input(input) } else { [[0.;CHANNELS];64] };
    for sample in &mut block {
        if state.running { if let Some(capture) = state.capture.as_mut() { capture.push([sample[0],sample[1]]); } }
        let gain = if state.muted { 0. } else { state.volume };
        for value in sample.iter_mut(){*value*=gain;}
        let measured:[f32;2]=std::array::from_fn(|c|(c..CHANNELS).step_by(2).map(|i|sample[i]).sum());
        for i in 0..2 { state.sum[i] += (measured[i] as f64).powi(2); state.peak[i] = state.peak[i].max(measured[i].abs()); }
        state.frames += 1;
        if state.frames >= state.rate / 30 {
            for i in 0..2 { state.levels[i] = db((state.sum[i] / state.frames as f64).sqrt() as f32); state.levels[i+2] = db(state.peak[i]); }
            state.sum = [0.;2]; state.peak = [0.;2]; state.frames = 0;
        }
    }
    block
}
impl Graph {
    pub fn ensure_document(&mut self,document:u64,title:&str)->Result<(),String>{
        if document>=crate::split_view::ASSISTANT_SESSION{return Ok(());}
        if let Some(route)=self.routes.iter_mut().find(|r|r.document==document){route.title=title.into();return Ok(());}
        let slot=(0..CHANNELS/2).find(|slot|!self.routes.iter().any(|r|r.channels[0]==slot*2+1)).ok_or("Session supports at most 32 independently routed stereo parts")?;
        self.routes.push(crate::session_document::AudioRoute{document,title:title.into(),channels:[slot*2+1,slot*2+2],target:"scratch".into()});Ok(())
    }
    pub fn command(&mut self,request:&str)->Result<String,String>{
        let v:serde_json::Value=if request.is_empty(){serde_json::json!({})}else{serde_json::from_str(request).map_err(|e|e.to_string())?};
        match v["action"].as_str().unwrap_or("routing"){
            "routing"=>{},
            "ensure"=>{for d in v["documents"].as_array().ok_or("documents required")?{self.ensure_document(d["key"].as_u64().ok_or("Document key required")?,d["name"].as_str().unwrap_or("Document"))?;}},
            "restore"=>{let routes:Vec<crate::session_document::AudioRoute>=serde_json::from_value(v["routes"].clone()).map_err(|e|e.to_string())?;Self::validate_routes(&routes)?;self.routes=routes;},
            "connect"|"disconnect"=>{
                let key=v["document"].as_u64().or_else(||v["from"].as_u64()).ok_or("Source document key required")?;
                let target=if v["action"]=="disconnect"{"off"}else{v["to"].as_str().or_else(||v["target"].as_str()).ok_or("to must be scratch or session")?};
                if !matches!(target,"scratch"|"session"|"off"){return Err("to must be scratch or session".into());}
                self.routes.iter_mut().find(|r|r.document==key).ok_or("Unknown audio document; inspect session routing")?.target=target.into();
            },_=>return Err("Audio routing action must be routing, connect or disconnect".into())
        }
        Ok(serde_json::json!({"routes":self.routes,"capacity":CHANNELS/2,"channel_numbering":"Pd 1-based","source_outlets":[1,2],"scratch_document":crate::split_view::ASSISTANT_SCRATCH,"session_document":crate::split_view::ASSISTANT_SESSION}).to_string())
    }
    pub fn validate_routes(routes:&[crate::session_document::AudioRoute])->Result<(),String>{
        let mut keys=std::collections::BTreeSet::new();let mut ports=std::collections::BTreeSet::new();
        for r in routes{if r.document>=crate::split_view::ASSISTANT_SESSION||!keys.insert(r.document)||!matches!(r.target.as_str(),"scratch"|"session"|"off")||r.channels[0]==0||r.channels[0]>=CHANNELS||r.channels[0]%2!=1||r.channels[1]!=r.channels[0]+1||r.channels[1]>CHANNELS||!ports.insert(r.channels[0]){return Err("Invalid or overlapping document audio ports".into());}}Ok(())
    }
    fn next(&mut self) -> [f32;2] {
        if self.cursor == 64 {
            self.nodes.retain(|_, state| state.strong_count() > 0);
            let mut scratch_input=[[0.;CHANNELS];64];let mut session_input=[[0.;CHANNELS];64];
            let scratch=self.nodes.get(&crate::split_view::ASSISTANT_SCRATCH).and_then(|s|s.upgrade());
            let scratch_running=scratch.as_ref().is_some_and(|s|{let s=s.lock().unwrap();s.running&&s.has_audio_input});
            self.running=false;
            for (&key,state) in &self.nodes{
                if key>=crate::split_view::ASSISTANT_SESSION{continue;}
                let Some(route)=self.routes.iter().find(|r|r.document==key)else{continue};
                if let Some(state)=state.upgrade(){
                    let mut state=state.lock().unwrap();self.running|=state.running&&!state.muted;
                    let output=render(&mut state,&[[0.;CHANNELS];64]);
                    let input=if route.target=="scratch"&&scratch_running{&mut scratch_input}else if route.target=="session"||route.target=="scratch"{&mut session_input}else{continue};
                    for i in 0..64{for c in 0..2{input[i][route.channels[c]-1]+=output[i][c];}}
                }
            }
            if let Some(state)=scratch{let mut state=state.lock().unwrap();if state.running{
                let output=render(&mut state,&scratch_input);
                for route in self.routes.iter().filter(|r|r.target=="scratch"){for i in 0..64{for c in 0..2{let port=route.channels[c]-1;session_input[i][port]+=output[i][port];}}}
            }}
            let mut mix:[[f32;2];64]=std::array::from_fn(|i|std::array::from_fn(|c|(c..CHANNELS).step_by(2).map(|port|session_input[i][port]).sum()));
            if let Some(state)=self.nodes.get(&crate::split_view::ASSISTANT_SESSION).and_then(|s|s.upgrade()){
                let mut state=state.lock().unwrap();if state.running{
                    let output=render(&mut state,&session_input);
                    if state.has_audio_input{mix=std::array::from_fn(|i|[output[i][0],output[i][1]]);}
                    else{for i in 0..64{for c in 0..2{mix[i][c]+=output[i][c];}}}
                }
            }
            let master = if self.muted { 0. } else { self.master };
            for frame in &mut mix { for sample in frame { *sample *= master; } }
            self.block = mix;
            self.cursor = 0;
        }
        let frame = self.block[self.cursor]; self.cursor += 1;
        for i in 0..2{self.sum[i]+=(frame[i] as f64).powi(2);self.peak[i]=self.peak[i].max(frame[i].abs());}self.frames+=1;
        if self.frames>=self.rate/30{for i in 0..2{self.levels[i]=db((self.sum[i]/self.frames as f64).sqrt() as f32);self.levels[i+2]=db(self.peak[i]);}self.sum=[0.;2];self.peak=[0.;2];self.frames=0;}
        frame
    }
}
pub(super) fn open(graph: Arc<Mutex<Graph>>) -> Result<Device, String> {
    let (tx, rx) = mpsc::sync_channel::<Result<u32,String>>(1);
    let (stop, wait) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let device = cpal::default_host().default_output_device().ok_or("No audio output device")?;
            let supported = device.default_output_config().map_err(|e|e.to_string())?;
            let config: cpal::StreamConfig = supported.clone().into();
            let stream = match supported.sample_format() {
                cpal::SampleFormat::F32 => stream::<f32>(&device, &config, graph.clone()),
                cpal::SampleFormat::I16 => stream::<i16>(&device, &config, graph.clone()),
                cpal::SampleFormat::U16 => stream::<u16>(&device, &config, graph.clone()),
                _ => return Err("Unsupported audio sample format".into()),
            }?;
            stream.play().map_err(|e|e.to_string())?;
            Ok((config.sample_rate, stream))
        })();
        match result {
            Ok((rate, stream)) => { if tx.send(Ok(rate)).is_ok() { let _ = wait.recv(); } drop(stream); }
            Err(error) => { let _ = tx.send(Err(error)); }
        }
    });
    Ok(Device { rate: rx.recv().map_err(|e|e.to_string())??, _stop: stop })
}
fn stream<T: cpal::SizedSample + cpal::FromSample<f32>>(device:&cpal::Device, config:&cpal::StreamConfig, graph:Arc<Mutex<Graph>>) -> Result<cpal::Stream,String> {
    let errors = graph.clone(); let channels = config.channels as usize;
    device.build_output_stream(*config, move |output:&mut[T], _| {
        let mut graph = graph.lock().unwrap();
        for frame in output.chunks_mut(channels) {
            let sample = graph.next();
            for (i, out) in frame.iter_mut().enumerate() { *out = T::from_sample(sample[i.min(1)].clamp(-1.,1.)); }
        }
    }, move |error| {
        if error.kind() != cpal::ErrorKind::Xrun {
            for state in errors.lock().unwrap().nodes.values().filter_map(|s|s.upgrade()) {
                let mut state = state.lock().unwrap(); state.running = false; state.error = Some(error.to_string());
            }
        }
    }, None).map_err(|e|e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state(source:&str,gain:f32)->Arc<Mutex<State>> {
        let mut engine=pd_runtime::native::Engine::new(48000).unwrap();
        let mut patch=crate::model::Patch::parse(source).unwrap();patch.ensure_ids(&mut 1);
        engine.editor_load(LiveDocument::new(&patch,false,true),&std::env::temp_dir()).unwrap();engine.set_dsp(true).unwrap();
        Arc::new(Mutex::new(State{has_audio_input:source.contains("adc~"),capture:None,engine,running:true,muted:false,volume:gain,levels:[-100.;4],sum:[0.;2],peak:[0.;2],frames:0,rate:48000,error:None}))
    }
    #[test]
    fn documents_flow_through_scratch_and_session_with_master_gain_once() {
        let tone=state("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.5;#X obj 20 80 dac~;#X connect 0 0 1 0;#X connect 0 0 1 1;",0.5);
        let route=crate::session_document::AudioRoute{document:1,title:"Tone".into(),channels:[1,2],target:"scratch".into()};
        let scratch=state(&crate::session_document::scratch_with_routes(&crate::session_document::scratch_source(),&[route.clone()]).unwrap(),1.);
        let session=state(&crate::session_document::source(&[(1,"Tone".into(),0.5,false)],0.4,false),1.);
        let mut graph=Graph{master:0.4,routes:vec![route],..Default::default()};
        for (key,node) in [(1,&tone),(crate::split_view::ASSISTANT_SCRATCH,&scratch),(crate::split_view::ASSISTANT_SESSION,&session)]{graph.nodes.insert(key,Arc::downgrade(node));}
        for _ in 0..512{let frame=graph.next();assert!((frame[0]-0.1).abs()<0.00001,"{frame:?}");assert_eq!(frame[0],frame[1]);}
        scratch.lock().unwrap().muted=true;
        for _ in 0..128{assert_eq!(graph.next(),[0.;2]);}
        scratch.lock().unwrap().muted=false;session.lock().unwrap().muted=true;
        for _ in 0..128{assert_eq!(graph.next(),[0.;2]);}
        session.lock().unwrap().muted=false;graph.muted=true;
        for _ in 0..128{assert_eq!(graph.next(),[0.;2]);}
        graph.muted=false;session.lock().unwrap().running=false;
        for _ in 0..128{assert!((graph.next()[0]-0.1).abs()<0.00001);}
        scratch.lock().unwrap().running=false;
        for _ in 0..128{assert!((graph.next()[0]-0.1).abs()<0.00001);}
    }
    #[test]
    fn part_effects_are_isolated_and_direct_routes_bypass_scratch(){
        let routes=(1..=3).map(|key|crate::session_document::AudioRoute{document:key,title:format!("Part {key}"),channels:[key as usize*2-1,key as usize*2],target:"scratch".into()}).collect::<Vec<_>>();
        let mut patch=crate::model::Patch::parse(&crate::session_document::scratch_with_routes(&crate::session_document::scratch_source(),&routes).unwrap()).unwrap();
        let bass=patch.nodes.iter().position(|n|n.text=="pd session-insert-2").unwrap();let fx=patch.children.get_mut(&bass).unwrap();
        for x in [20.,200.]{fx.nodes.push(crate::model::Node{kind:"obj".into(),text:"*~ 0".into(),x,y:110.});}
        fx.wires=vec![(0,5),(5,2),(1,6),(6,3)].into_iter().map(|(from,to)|crate::model::Wire{from,outlet:0,to,inlet:0}).collect();
        let scratch=state(&patch.source(),1.);
        let channels=routes.iter().map(|r|(r.document,r.title.clone(),1.,false)).collect::<Vec<_>>();
        let session=state(&crate::session_document::source_with_routes(&channels,1.,false,&routes),1.);
        let tones=(1..=3).map(|key|state(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ {};#X obj 20 80 dac~;#X connect 0 0 1 0;#X connect 0 0 1 1;",key as f32*0.1),1.)).collect::<Vec<_>>();
        let mut graph=Graph{routes,master:1.,..Default::default()};
        for(i,node)in tones.iter().enumerate(){graph.nodes.insert(i as u64+1,Arc::downgrade(node));}
        graph.nodes.insert(crate::split_view::ASSISTANT_SCRATCH,Arc::downgrade(&scratch));graph.nodes.insert(crate::split_view::ASSISTANT_SESSION,Arc::downgrade(&session));
        // Only Bass's effect is muted; Drums and Melody still reach Session.
        for _ in 0..128{assert!((graph.next()[0]-0.4).abs()<0.00001);}
        graph.command(r#"{"action":"connect","document":2,"to":"session"}"#).unwrap();
        for _ in 0..128{assert!((graph.next()[0]-0.6).abs()<0.00001);}
        scratch.lock().unwrap().muted=true;
        for _ in 0..128{assert!((graph.next()[0]-0.2).abs()<0.00001);}
        graph.command(r#"{"action":"disconnect","document":2}"#).unwrap();
        for _ in 0..128{assert_eq!(graph.next(),[0.;2]);}
    }
    #[test]
    fn port_allocation_is_stable_persistable_and_rejects_aliases(){
        let mut graph=Graph::default();for key in 0..32{graph.ensure_document(key,&format!("Part {key}")).unwrap();}
        assert!(graph.ensure_document(32,"Overflow").is_err());
        let before=graph.routes[2].channels;graph.command(r#"{"action":"connect","document":2,"to":"session"}"#).unwrap();assert_eq!(graph.routes[2].channels,before);
        let saved=graph.routes.clone();let mut restored=Graph::default();restored.command(&serde_json::json!({"action":"restore","routes":saved}).to_string()).unwrap();assert_eq!(restored.routes,graph.routes);
        let mut invalid=saved;invalid[1].channels=invalid[0].channels;assert!(Graph::validate_routes(&invalid).is_err());
    }
}
