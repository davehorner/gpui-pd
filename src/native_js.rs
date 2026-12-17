//! A bounded, synchronous JavaScript console. Each Run owns its JS context.
use rquickjs::{Context,Runtime,Function,Exception,Ctx};
use std::{cell::RefCell,rc::Rc,time::{Instant,Duration}};
pub fn run(source:&str,command:impl FnMut(&str,&str)->Result<String,String>+'static)->Result<Vec<String>,String>{
    let runtime=Runtime::new().map_err(|e|e.to_string())?;
    runtime.set_memory_limit(32*1024*1024);runtime.set_max_stack_size(512*1024);
    let deadline=Instant::now()+Duration::from_secs(1);runtime.set_interrupt_handler(Some(Box::new(move||Instant::now()>=deadline)));
    let context=Context::full(&runtime).map_err(|e|e.to_string())?;let output=Rc::new(RefCell::new(Vec::new()));let command=Rc::new(RefCell::new(command));
    let result=context.with(|ctx|->rquickjs::Result<()>{
        ctx.globals().set("__pdCommand",Function::new(ctx.clone(),move |js:Ctx<'_>,name:String,argument:String|{command.borrow_mut()(&name,&argument).map_err(|e|Exception::throw_message(&js,&e))})?)?;
        let printed=output.clone();ctx.globals().set("__pdPrint",Function::new(ctx.clone(),move |text:String|{let mut lines=printed.borrow_mut();if lines.len()<200{lines.push(text.chars().take(8192).collect());}})?)?;
        ctx.eval::<(),_>(include_str!("console-api.js"))?;
        match ctx.eval::<(),_>(source){Ok(())=>Ok(()),Err(error)=>{let value=ctx.catch();let message=value.as_object().cloned().and_then(Exception::from_object).map(|e|e.to_string()).unwrap_or_else(||error.to_string());output.borrow_mut().push(format!("Error: {message}"));Err(error)}}
    });
    // Dispose of the context and its host callbacks after each Run.
    drop(context);drop(runtime);let lines=output.take();match result{Ok(())=>Ok(lines),Err(_)=>Err(lines.join("\n"))}
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn ui_patch_triggers_request_their_named_embedded_scripts(){
        let mut patch=crate::model::Patch::parse(include_str!("../patches/tests/javascript-ui.pd")).unwrap();patch.ensure_ids(&mut 1);
        let mut engine=pd_runtime::native::Engine::new(48000).unwrap();engine.editor_sync(crate::live::LiveDocument::new(&patch,false,true),&std::env::temp_dir()).unwrap();engine.take_prints();
        for wire in &patch.wires{let name=patch.nodes[wire.to].text.strip_prefix("js ").unwrap();engine.message(&format!("__gpui_in_{}",patch.ids[wire.from]),"bang",&[]).unwrap();let output=engine.take_prints();assert!(output.contains(&format!("__GPUI_JS__:{name}")),"{name}: {output}");assert!(!output.contains("couldn't create"));}
    }
    #[test]fn all_ui_patch_scripts_round_trip_and_use_supported_ui_commands(){
        let patch=crate::model::Patch::parse(include_str!("../patches/tests/javascript-ui.pd")).unwrap();let round=crate::model::Patch::parse(&patch.source()).unwrap();
        let names=patch.nodes.iter().filter_map(|n|n.text.strip_prefix("js ")).collect::<Vec<_>>();assert_eq!(names.len(),14);
        for name in names{
            let script=crate::patch_script::read(&patch,name).unwrap();assert_eq!(crate::patch_script::read(&round,name).unwrap(),script);
            let nodes=serde_json::to_value(&patch.nodes).unwrap();
            run(&script,move|command,argument|{if command=="schedule-command"{let v:serde_json::Value=serde_json::from_str(argument).unwrap();assert!(matches!(v["command"].as_str().unwrap(),"sidebar"|"status"|"chrome"|"dock"|"menu"|"catalog"|"help"|"canvas-view"|"agent-pointer"|"session"));}
                Ok(match command{"current"=>serde_json::json!({"nodes":nodes}).to_string(),"sidebar"=>r#"{"visible":true,"width":220}"#.into(),"dock"=>r#"{"open":false,"selected_panel":"source"}"#.into(),"status"=>r#"{"text":"","level":"info","progress":null,"visible":true}"#.into(),"canvas-view"=>r#"{"fitted":false}"#.into(),_=>"{}".into()})
            }).unwrap_or_else(|error|panic!("{name}: {error}"));
        }
    }
    #[test]fn scratch_helper_uses_shared_session_api(){
        let calls=Rc::new(RefCell::new(Vec::new()));let saved=calls.clone();
        run("pd.scratch();pd.scratch({activate:true});",move|name,arg|{saved.borrow_mut().push((name.to_owned(),serde_json::from_str::<serde_json::Value>(arg).unwrap()));Ok("{}".into())}).unwrap();
        let calls=calls.borrow();assert_eq!(calls.len(),2);assert_eq!(calls[0].0,"session");assert_eq!(calls[0].1,serde_json::json!({"action":"scratch"}));assert_eq!(calls[1].1,serde_json::json!({"action":"scratch","activate":true}));
    }
    #[test]fn console_example_and_errors_reach_the_host(){let calls=Rc::new(RefCell::new(vec![]));let recorded=calls.clone();let logs=run(include_str!("console-inspect.js"),move |name,_|{recorded.borrow_mut().push(name.to_owned());Ok(r#"{"nodes":[],"wires":[],"ids":[]}"#.into())}).unwrap();assert_eq!(*calls.borrow(),["current"]);assert!(logs.join(" ").contains("0 objects"));assert!(run("throw new Error('test failure')",|_,_|Ok(String::new())).unwrap_err().contains("test failure"));}
    #[test]fn tone_example_produces_stereo_audio_and_a_live_plot(){
        let engine=Rc::new(RefCell::new(pd_runtime::native::Engine::new(48000).unwrap()));let host=engine.clone();let started=Rc::new(std::cell::Cell::new(false));let host_started=started.clone();
        let events=Rc::new(RefCell::new(Vec::<serde_json::Value>::new()));let queued=events.clone();
        let logs=run(include_str!("console-tone.js"),move|name,argument|match name{"load"=>{let mut patch=crate::model::Patch::parse(argument)?;patch.ensure_ids(&mut 1);host.borrow_mut().editor_sync(crate::live::LiveDocument::new(&patch,false,true),&std::env::temp_dir())?;Ok(String::new())},"start"=>{host_started.set(true);Ok(String::new())},"schedule-message"=>{queued.borrow_mut().push(serde_json::from_str(argument).unwrap());Ok(String::new())},"document-name"=>Ok(String::new()),_=>Err(format!("Unexpected command {name}"))}).unwrap();
        assert!(started.get());assert!(logs.join(" ").contains("15 seconds"));let mut engine=engine.borrow_mut();let mut energy=[0.;2];let mut tail_energy=0.;let mut events=events.borrow().clone();events.sort_by_key(|e|e["delay"].as_u64().unwrap());assert_eq!(events.len(),33);let mut next=0;for frame in 0..(48000*16){while next<events.len()&&events[next]["delay"].as_u64().unwrap()*48<=frame{let event=&events[next];let receiver=event["receiver"].as_str().unwrap();if event["selector"]=="bang"{engine.send_bang(receiver).unwrap();}else{engine.send_float(receiver,event["values"][0].as_f64().unwrap() as f32).unwrap();}next+=1;}let sample=engine.next_stereo();for i in 0..2{assert!(sample[i].is_finite());energy[i]+=sample[i]*sample[i];if frame>48000*15+24000{tail_energy+=sample[i]*sample[i];}}}assert!(tail_energy<1e-10,"Demo must become silent: {tail_energy}");assert_eq!(next,33);assert!(energy.iter().all(|v|*v>1.));assert!(engine.editor_arrays().iter().any(|(_,data)|data.len()==256&&data.iter().any(|v|v.abs()>0.1)));
    }
    #[test]fn creation_deletes_its_labeled_button_before_loading_the_demo(){
        let calls=Rc::new(RefCell::new(Vec::new()));let recorded=calls.clone();
        let source=format!("{}\n{}",include_str!("console-creation.js"),include_str!("console-tone.js"));
        run(&source,move|name,argument|{recorded.borrow_mut().push(name.to_string());match name{
            "current"=>Ok(r#"{"nodes":[{"text":"JavaScript creation test"},{"text":"bng 28 250 50 0 gpui-js-creation empty js creation"}]}"#.into()),
            "select"=>{assert_eq!(argument,"[1]");Ok(String::new())},
            "load"=>{assert!(argument.contains("text define -k demo"));assert!(argument.contains("js demo"));assert!(!argument.contains("gpui-js-creation"));assert!(argument.contains("pd voice"));Ok(String::new())},
            _=>Ok(String::new())}}).unwrap();
        assert_eq!(&calls.borrow()[..4],["current","select","delete","load"]);
    }
    #[test]fn loadbang_requests_embedded_onbang_script_in_native_pd(){
        let mut engine=pd_runtime::native::Engine::new(48000).unwrap();
        let mut patch=crate::model::Patch::parse(include_str!("../patches/tests/javascript-creation.pd")).unwrap();patch.ensure_ids(&mut 1);
        engine.editor_sync(crate::live::LiveDocument::new(&patch,false,true),&std::env::temp_dir()).unwrap();
        let prints=engine.take_prints();assert!(prints.contains("__GPUI_JS__:onload"),"{prints}");assert!(!prints.contains("couldn't create"),"{prints}");
        let script=crate::patch_script::read(&patch,"onbang").unwrap();let calls=Rc::new(RefCell::new(Vec::new()));let recorded=calls.clone();
        run(&script,move|name,_|{recorded.borrow_mut().push(name.to_string());Ok(if name=="current"{r#"{"nodes":[{"text":"js onbang"}]}"#.into()}else{String::new()})}).unwrap();assert_eq!(&calls.borrow()[..4],["current","select","delete","load"]);
    }
    #[test]fn commands_are_synchronous_and_timeout_returns(){let mut count=0;let logs=run("pd.add('osc~ 220');pd.print(pd.current().nodes.length);",move |name,_|{if name=="add"{count+=1;Ok("0".into())}else{Ok(format!("{{\"nodes\":[{}],\"wires\":[]}}",count))}}).unwrap();assert_eq!(logs,["1"]);assert!(run("while(true){}",|_,_|Ok(String::new())).unwrap_err().contains("Error"));}
}
