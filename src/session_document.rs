//! A real, editable Pd document whose named control buses address session channels.
#[derive(Clone,Debug,PartialEq,serde::Serialize,serde::Deserialize)]
pub(crate) struct AudioRoute{pub document:u64,pub title:String,pub channels:[usize;2],pub target:String}

pub(crate) fn source(channels:&[(u64,String,f32,bool)],master:f32,muted:bool)->String{
    let routes=channels.iter().filter(|(key,_,_,_)|*key<crate::split_view::ASSISTANT_SESSION).enumerate().map(|(i,(key,title,_,_))|AudioRoute{document:*key,title:title.clone(),channels:[i*2+1,i*2+2],target:"scratch".into()}).collect::<Vec<_>>();
    source_with_routes(channels,master,muted,&routes)
}
pub(crate) fn source_with_routes(channels:&[(u64,String,f32,bool)],master:f32,muted:bool,routes:&[AudioRoute])->String{
    let mut source=format!("#N canvas 0 0 420 {} 12;\n#X text 12 8 Session mixer;\n",110+channels.len()*66);
    let mut buses=Vec::new();let mut root_nodes=1;
    for (row,(key,title,gain,mute)) in std::iter::once(("all".to_owned(),"Master".to_owned(),master,muted)).chain(channels.iter().map(|(key,title,gain,mute)|(key.to_string(),title.clone(),*gain,*mute))).enumerate(){
        let y=38+row*66;let title=title.replace(['\n','\r']," ").replace(';',"\\;").replace(',',"\\,");
        source.push_str(&format!("#X text 12 {y} {title};\n"));
        source.push_str(&format!("#X obj 14 {} hsl 128 18 0 1 0 0 gpui-session-{key}-volume empty volume 0 -8 0 10 #d6e8ff #2466aa #2466aa {} 1;\n",y+28,(gain.clamp(0.,1.)*12700.).round() as i32));
        source.push_str(&format!("#X obj 174 {} tgl 18 0 gpui-session-{key}-mute empty mute 0 -8 0 10 #d6e8ff #2466aa #2466aa {} 1;\n",y+28,usize::from(mute)));
        source.push_str(&format!("#X obj 245 {} bng 18 250 50 0 gpui-session-{key}-start empty play 0 -8 0 10 #d6e8ff #2466aa #2466aa;\n",y+28));
        source.push_str(&format!("#X obj 305 {} bng 18 250 50 0 gpui-session-{key}-stop empty stop 0 -8 0 10 #d6e8ff #2466aa #2466aa;\n",y+28));
        root_nodes+=5;
        if let Ok(document)=key.parse::<u64>(){if let Some(route)=routes.iter().find(|r|r.document==document){
            let via=route.target=="scratch";
            source.push_str(&format!("#X obj 360 {} tgl 18 0 gpui-session-{key}-route empty Scratch 0 -8 0 10 #d6e8ff #2466aa #2466aa {} 1;\n",y+28,usize::from(via)));
            root_nodes+=1;buses.push((format!("gpui-session-{key}-route"),format!("__GPUI_SESSION__:{key}:route")));
        }}
        for command in ["volume","mute","start","stop"]{buses.push((format!("gpui-session-{key}-{command}"),format!("__GPUI_SESSION__:{key}:{command}")));}
    }
    source.push_str("#N canvas 0 0 700 600 routing 0;\n");
    for (i,(bus,print))in buses.iter().enumerate(){source.push_str(&format!("#X obj 20 {} r {bus};\n#X obj 330 {} print {print};\n",20+i*30,20+i*30));}
    for i in 0..buses.len(){source.push_str(&format!("#X connect {} 0 {} 0;\n",i*2,i*2+1));}
    source.push_str("#X restore 320 8 pd routing;\n");
    // Each ADC pair is a distinct document return, mixed only inside Session.
    let first=root_nodes+1;
    let pairs=if routes.is_empty(){vec![[1,2]]}else{routes.iter().map(|r|r.channels).collect()};
    let dac=first+pairs.len();
    for(i,pair)in pairs.iter().enumerate(){source.push_str(&format!("#X obj {} {} adc~ {} {};\n",12+i*150,104+channels.len()*66,pair[0],pair[1]));}
    source.push_str(&format!("#X obj 12 {} dac~ 1 2;\n",150+channels.len()*66));
    for i in 0..pairs.len(){source.push_str(&format!("#X connect {} 0 {dac} 0;\n#X connect {} 1 {dac} 1;\n",first+i,first+i));}source
}

/// Scratch is a stereo insert with explicit Pd signal ports for shared routing.
pub(crate) fn legacy_scratch_source()->String{
    "#N canvas 0 0 520 330 12;\n#X text 20 15 Documents -> Scratch -> Session;\n#X obj 20 55 adc~ 1 2;\n#N canvas 0 0 420 260 session-insert 0;\n#X obj 20 30 inlet~;\n#X obj 180 30 inlet~;\n#X obj 20 170 outlet~;\n#X obj 180 170 outlet~;\n#X text 20 95 Insert shared effects between these stereo ports;\n#X connect 0 0 2 0;\n#X connect 1 0 3 0;\n#X restore 20 115 pd session-insert;\n#X obj 20 175 dac~ 1 2;\n#X text 20 230 Shared transport: r gpui-session-play / r gpui-session-stop;\n#X connect 1 0 2 0;\n#X connect 1 1 2 1;\n#X connect 2 0 3 0;\n#X connect 2 1 3 1;\n".into()
}

pub(crate) fn scratch_source()->String{"#N canvas 0 0 900 650 12;\n#X text 20 15 Separate document inputs -> per-part effects -> Session;\n".into()}
pub(crate) fn scratch_with_routes(source:&str,routes:&[AudioRoute])->Result<String,String>{
    let mut source=if same_structure(source,&legacy_scratch_source()){scratch_source()}else{source.to_owned()};
    for (slot,route) in routes.iter().enumerate(){
        let name=format!("session-insert-{}",route.document);
        if source.contains(&format!("pd {name};")){continue;}
        // Preserve an existing user effect on a pair instead of adding a second pass-through.
        let adc=format!("adc~ {} {}",route.channels[0],route.channels[1]);
        if crate::model::Patch::parse(&source)?.nodes.iter().any(|n|n.text==adc){continue;}
        let n=crate::model::Patch::parse(&source)?.nodes.len();let x=20+(slot%3)*290;let y=60+(slot/3)*280;
        let title=route.title.replace([';',',','\n','\r']," ");
        source.push_str(&format!("#X text {x} {y} {title};\n#X obj {x} {} {adc};\n#N canvas 0 0 420 240 {name} 0;\n#X obj 20 25 inlet~;\n#X obj 200 25 inlet~;\n#X obj 20 170 outlet~;\n#X obj 200 170 outlet~;\n#X text 20 90 Insert effects for this part only;\n#X connect 0 0 2 0;\n#X connect 1 0 3 0;\n#X restore {x} {} pd {name};\n#X obj {x} {} dac~ {} {};\n#X connect {} 0 {} 0;\n#X connect {} 1 {} 1;\n#X connect {} 0 {} 0;\n#X connect {} 1 {} 1;\n",y+35,y+95,y+155,route.channels[0],route.channels[1],n+1,n+2,n+1,n+2,n+2,n+3,n+2,n+3));
    }
    Ok(source)
}

/// Extend an edited mixer without replacing its controls, notes, or master effects.
pub(crate) fn extend_edited_session(source:&str,baseline:&str,channels:&[(u64,String,f32,bool)],routes:&[AudioRoute])->Result<String,String>{
    let mut source=source.to_owned();
    fn has_adc(p:&crate::model::Patch,pair:[usize;2])->bool{p.nodes.iter().any(|n|n.kind=="obj"&&(n.text==format!("adc~ {} {}",pair[0],pair[1])||pair==[1,2]&&n.text=="adc~"))}
    fn has_strip(p:&crate::model::Patch,key:u64)->bool{let bus=format!("gpui-session-{key}-volume");p.nodes.iter().any(|n|crate::model::atoms(&n.text).iter().any(|a|a==&bus))}
    let base=crate::model::Patch::parse(baseline).unwrap_or_else(|_|crate::model::Patch::empty("Session"));
    for(key,title,gain,muted)in channels.iter().filter(|(key,_,_,_)|*key<crate::split_view::ASSISTANT_SESSION){
        let Some(route)=routes.iter().find(|r|r.document==*key)else{continue};
        let current=crate::model::Patch::parse(&source)?;
        if !has_strip(&current,*key)&&!has_strip(&base,*key){
            let y=current.nodes.iter().map(|n|n.y).fold(0_f32,f32::max)as usize+80;
            let title=title.replace([';',',','\n','\r']," ");
            source.push_str(&format!("#X text 12 {y} {title};\n#X obj 14 {} hsl 128 18 0 1 0 0 gpui-session-{key}-volume empty volume 0 -8 0 10 #d6e8ff #2466aa #2466aa {} 1;\n#X obj 174 {} tgl 18 0 gpui-session-{key}-mute empty mute 0 -8 0 10 #d6e8ff #2466aa #2466aa {} 1;\n#X obj 245 {} bng 18 250 50 0 gpui-session-{key}-start empty play 0 -8 0 10 #d6e8ff #2466aa #2466aa;\n#X obj 305 {} bng 18 250 50 0 gpui-session-{key}-stop empty stop 0 -8 0 10 #d6e8ff #2466aa #2466aa;\n#X obj 360 {} tgl 18 0 gpui-session-{key}-route empty Scratch 0 -8 0 10 #d6e8ff #2466aa #2466aa {} 1;\n",y+28,(gain.clamp(0.,1.)*12700.).round(),y+28,usize::from(*muted),y+28,y+28,y+28,usize::from(route.target=="scratch")));
            source.push_str(&format!("#N canvas 0 0 600 250 session-channel-{key} 0;\n"));
            for(i,command)in ["volume","mute","start","stop","route"].iter().enumerate(){source.push_str(&format!("#X obj 20 {} r gpui-session-{key}-{command};\n#X obj 260 {} print __GPUI_SESSION__:{key}:{command};\n",20+i*40,20+i*40));}
            for i in 0..5{source.push_str(&format!("#X connect {} 0 {} 0;\n",i*2,i*2+1));}
            source.push_str(&format!("#X restore 430 {} pd session-channel-{key};\n",y+28));
        }
        let current=crate::model::Patch::parse(&source)?;
        if has_adc(&current,route.channels)||has_adc(&base,route.channels){continue;}
        let reference=current.nodes.iter().position(|n|n.kind=="obj"&&n.text.split_whitespace().next()==Some("adc~"));
        let mut destinations:[Vec<(usize,usize)>;2]=Default::default();
        if let Some(reference)=reference{for w in current.wires.iter().filter(|w|w.from==reference&&w.outlet<2){destinations[w.outlet].push((w.to,w.inlet));}}
        let y=current.nodes.iter().map(|n|n.y).fold(0_f32,f32::max)as usize+50;
        let input=current.nodes.len();source.push_str(&format!("#X obj 12 {y} adc~ {} {};\n",route.channels[0],route.channels[1]));
        if destinations.iter().all(Vec::is_empty){source.push_str(&format!("#X obj 200 {y} dac~ 1 2;\n"));destinations=[vec![(input+1,0)],vec![(input+1,1)]];}
        for(c,sinks)in destinations.iter().enumerate(){for(to,inlet)in sinks{source.push_str(&format!("#X connect {input} {c} {to} {inlet};\n"));}}
    }
    Ok(source)
}

/// Prefer explicit receivers. Otherwise use a clearly labelled Play/Start/Run control.
pub(crate) fn transport_targets(doc:&crate::live::LiveDocument,play:bool)->Vec<(String,String,Vec<crate::Atom>)>{
    let bus=if play{"gpui-session-play"}else{"gpui-session-stop"};
    if doc.nodes.iter().any(|n|{let a=crate::model::atoms(&n.text);n.kind=="obj"&&matches!(a.first().map(String::as_str),Some("r"|"receive"))&&a.get(1).is_some_and(|v|v==bus)}){return vec![(bus.into(),"bang".into(),vec![])];}
    doc.nodes.iter().filter_map(|n|{
        let node=crate::model::Node{kind:n.kind.clone(),text:n.text.clone(),x:n.x,y:n.y};let widget=node.widget()?;
        let label=widget.label.trim().to_ascii_lowercase();
        let is_play=matches!(label.as_str(),"play"|"start"|"run");let is_stop=matches!(label.as_str(),"stop");
        let selector=if widget.name=="tgl"&&is_play{"float"}else if widget.name=="bng"&&if play{is_play}else{is_stop}{"bang"}else{return None};
        Some((format!("__gpui_in_{}",n.id),selector.into(),if selector=="float"{vec![crate::Atom::Float(if play{1.}else{0.})]}else{vec![]}))
    }).collect()
}
#[cfg(test)]mod transport_tests{
    fn document(source:&str)->crate::live::LiveDocument{let mut patch=crate::model::Patch::parse(source).unwrap();patch.ensure_ids(&mut 1);crate::live::LiveDocument::new(&patch,false,true)}
    #[cfg(feature="native-host")]
    #[test]fn labelled_play_is_triggered_but_unrelated_bangs_are_not(){
        let doc=document("#N canvas 0 0 500 400 12;#X obj 20 20 bng 20 250 50 0 empty empty START 0 -10 0 12 #ffffff #000000 #000000;#X obj 20 60 print transport-start;#X obj 200 20 bng 20 250 50 0 empty empty RANDOM 0 -10 0 12 #ffffff #000000 #000000;#X connect 0 0 1 0;");
        let targets=super::transport_targets(&doc,true);assert_eq!(targets.len(),1);
        let mut engine=pd_runtime::native::Engine::new(48000).unwrap();engine.editor_load(doc,&std::env::temp_dir()).unwrap();engine.take_prints();
        for(receiver,selector,values)in targets{engine.send_message(&receiver,&selector,&values).unwrap();}
        assert!(engine.take_prints().contains("transport-start: bang"));
    }
    #[test]fn explicit_transport_bus_prevents_duplicate_control_activation(){
        let doc=document("#N canvas 0 0 400 300 12;#X obj 20 20 r gpui-session-play;#X obj 20 80 bng 20 250 50 0 empty empty PLAY 0 -10 0 12 #ffffff #000000 #000000;");
        assert_eq!(super::transport_targets(&doc,true),vec![("gpui-session-play".into(),"bang".into(),vec![])]);
        assert!(super::transport_targets(&doc,false).is_empty());
    }
}
#[cfg(test)]mod tests{#[test]fn mixer_is_a_plain_pd_patch_with_wired_session_buses(){let source=super::source(&[(1,"Shaker".into(),0.7,false),(2,"Loop".into(),0.3,true)],0.4,false);let patch=crate::model::Patch::parse(&source).unwrap();assert_eq!(patch.children.len(),1);let routing=patch.children.values().next().unwrap();assert_eq!(routing.wires.len(),14);assert!(source.contains("gpui-session-1-volume"));assert!(source.contains("__GPUI_SESSION__:2:mute"));assert!(!source.contains("else/"));}}

/// Live Pd feedback changes saved widget values without changing the generated wiring.
pub(crate) fn same_structure(a:&str,b:&str)->bool{
    fn normalized(source:&str)->Vec<String>{source.lines().map(|line|{
        let mut words=line.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
        if words.get(0).map(String::as_str)==Some("#X")&&words.get(1).map(String::as_str)==Some("obj"){
            let value=match words.get(4).map(String::as_str){Some("hsl")=>Some(21),Some("tgl")=>Some(17),_=>None};
            if let Some(index)=value{if let Some(word)=words.get_mut(index){*word="VALUE".into();}}
        }words.join(" ")
    }).collect()}
    normalized(a)==normalized(b)
}

#[cfg(test)]mod feedback_tests{
 #[test]fn saved_route_widgets_follow_connections_instead_of_stale_feedback(){
  let channels=vec![(0,"Drums".into(),1.,false),(1,"Bass".into(),1.,false)];
  let stale=super::source(&channels,0.4,false).replace("#2466aa 1 1;","#2466aa 0 1;");
  let routes=vec![super::AudioRoute{document:0,title:"Drums".into(),channels:[1,2],target:"scratch".into()},super::AudioRoute{document:1,title:"Bass".into(),channels:[3,4],target:"session".into()}];
  let result=super::with_routes_and_levels(&stale,&[(0,(1.,false)),(1,(1.,false))].into_iter().collect(),(0.4,false),&routes).unwrap();
  let patch=crate::model::Patch::parse(&result).unwrap();
  for node in patch.nodes{if let Some(value)=super::route_value(&node.text,&routes){assert_eq!(crate::model::atoms(&node.text)[13],value.to_string());}}
 }
 #[test]fn slider_feedback_does_not_block_channel_updates(){let a=super::source(&[(1,"Tone".into(),0.7,false)],0.4,false);let b=a.replace("8890 1;","6758.0166 1;").replace("#2466aa 0 1;","#2466aa 1 1;");assert!(super::same_structure(&a,&b));assert!(!super::same_structure(&a,&a.replace("gpui-session-1-volume","other-volume")));}
}

/// A small embedded control canvas has no full-editor minimum or spare drawing area.
pub(crate) fn canvas_extent(p:&crate::model::Patch,bounded:bool)->[f32;2]{
    let margin=if bounded{16.}else{80.};
    p.nodes.iter().enumerate().fold(if bounded{[0.,0.]}else{[1000.,650.]},|v,(i,n)|{let(w,h)=p.dimensions(i);[v[0].max(n.x+w+margin),v[1].max(n.y+h+margin)]})
}
#[cfg(test)]mod bounds_tests{#[test]fn mixer_does_not_inherit_full_editor_blank_space(){let p=crate::model::Patch::parse(&super::source(&[(1,"Tone".into(),1.,false)],0.4,false)).unwrap();let compact=super::canvas_extent(&p,true);assert!(compact[0]<500.&&compact[1]<300.,"{compact:?}");assert_eq!(super::canvas_extent(&p,false),[1000.,650.]);}}

/// Keep named mixer controls consistent with the actual host state without changing custom wiring.
pub(crate) fn bus_value(text:&str,channels:&std::collections::BTreeMap<u64,(f32,bool)>,master:(f32,bool))->Option<f32>{
 let atoms=crate::model::atoms(text);let send=match atoms.first()?.as_str(){"hsl"|"vsl"=>atoms.get(7)?,"tgl"=>atoms.get(3)?,_=>return None};let(target,command)=send.strip_prefix("gpui-session-")?.rsplit_once('-')?;let state=if target=="all"{master}else{*channels.get(&target.parse().ok()?)?};match command{"volume"=>Some(state.0),"mute"=>Some(if state.1{1.}else{0.}),_=>None}
}
pub(crate) fn with_levels(source:&str,channels:&std::collections::BTreeMap<u64,(f32,bool)>,master:(f32,bool))->Result<String,String>{
 with_routes_and_levels(source,channels,master,&[])
}
pub(crate) fn route_value(text:&str,routes:&[AudioRoute])->Option<f32>{
 let atoms=crate::model::atoms(text);if atoms.first()?.as_str()!="tgl"{return None;}
 let key=atoms.get(3)?.strip_prefix("gpui-session-")?.strip_suffix("-route")?.parse::<u64>().ok()?;
 routes.iter().find(|r|r.document==key).map(|r|if r.target=="scratch"{1.}else{0.})
}
pub(crate) fn with_routes_and_levels(source:&str,channels:&std::collections::BTreeMap<u64,(f32,bool)>,master:(f32,bool),routes:&[AudioRoute])->Result<String,String>{
 let mut patch=crate::model::Patch::parse(source)?;
 fn apply(p:&mut crate::model::Patch,channels:&std::collections::BTreeMap<u64,(f32,bool)>,master:(f32,bool),routes:&[AudioRoute]){
  for n in &mut p.nodes{let Some(value)=route_value(&n.text,routes).or_else(||bus_value(&n.text,channels,master))else{continue};let Some(widget)=n.widget()else{continue};let slot=if widget.name=="tgl"{13}else{17};
   let mut spans=Vec::new();let mut start=None;let mut escaped=false;for(i,c)in n.text.char_indices(){if c.is_whitespace()&&!escaped{if let Some(start)=start.take(){spans.push(start..i);}}else{start.get_or_insert(i);}if escaped{escaped=false;}else if c=='\\'{escaped=true;}}if let Some(start)=start{spans.push(start..n.text.len());}
   if let Some(range)=spans.get(slot){let stored=if widget.name=="tgl"{value}else{widget.fraction(value)*100.*(if widget.name=="hsl"{widget.width}else{widget.height}-1.)};n.text.replace_range(range.clone(),&format!("{}",stored.round()));}
  }
  for child in p.children.values_mut(){apply(child,channels,master,routes);}
 }
 apply(&mut patch,channels,master,routes);Ok(patch.source())
}
