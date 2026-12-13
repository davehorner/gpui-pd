#![cfg(all(feature="native",not(target_family="wasm")))]
use pd_runtime::native::Engine;

fn setup(child:&str,object:&str)->Engine {
    let mut engine=Engine::new(48000).unwrap();
    let parent=format!("#N canvas 0 0 500 400 12;#X obj 20 20 r control;#X obj 20 60 {object};#X obj 20 100 print child;#X obj 20 150 dac~;#X obj 240 20 sig~ 0.25;#X obj 340 20 sig~ 0.5;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;#X connect 1 2 3 1;#X connect 4 0 1 0;#X connect 5 0 1 1;");
    engine.load_assets("parent.pd",&[("parent.pd",parent.as_bytes()),("child.pd",child.as_bytes())]).unwrap();
    engine.take_prints();engine
}
fn start(engine:&mut Engine){engine.message("control","pd~",&["start".into(),"-nogui".into(),"child.pd".into()]).unwrap();}
#[test]
fn child_audio_start_stop_and_restart(){
    let mut engine=setup("#N canvas 0 0 400 300 12;#X obj 20 20 adc~;#X obj 20 60 *~ 2;#X obj 160 60 *~ 0.5;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 0 1 2 0;#X connect 1 0 3 0;#X connect 2 0 3 1;","pd~");
    for _ in 0..3{
        start(&mut engine);engine.render_block();let block=engine.render_block();
        assert!(block.iter().all(|f|(f[0]-0.5).abs()<0.00001&&(f[1]-0.25).abs()<0.00001),"{:?}",block[0]);
        engine.message("control","pd~",&["stop".into()]).unwrap();engine.render_block();assert!(engine.render_block().iter().all(|f|*f==[0.,0.]));
    }
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}
#[test]
fn child_messages_and_stdout_are_isolated_and_relayed(){
    let mut engine=setup("#N canvas 0 0 400 300 12;#X obj 20 20 r ping;#X obj 20 60 stdout;#X connect 0 0 1 0;","pd~");
    start(&mut engine);
    engine.message("control","ping",&["hello".into(),42.into()]).unwrap();
    let prints=engine.take_prints();assert!(prints.contains("child: hello 42"),"{prints}");
    assert!(engine.message("ping","bang",&[]).is_err(),"Child receivers must not bind in the parent");
}
#[test]
fn missing_child_reports_error_without_silencing_parent(){
    let mut engine=setup("#N canvas 0 0 400 300 12;","pd~");
    engine.message("control","pd~",&["start".into(),"missing.pd".into()]).unwrap();
    assert!(engine.take_prints().contains("cannot find missing.pd"));
    start(&mut engine);engine.render_block();assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn child_starts_during_loadbang_and_reports_its_errors(){
    let mut engine=Engine::new(48000).unwrap();
    let parent=b"#N canvas 0 0 400 300 12;#X obj 20 20 loadbang;#X msg 20 60 pd~ start child.pd;#X obj 20 100 pd~ -ninsig 0 -noutsig 1;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 1 3 0;";
    let child=b"#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.375;#X obj 20 60 dac~;#X obj 200 20 deliberately-missing-child-class;#X connect 0 0 1 0;";
    engine.load_assets("parent.pd",&[("parent.pd",parent),("child.pd",child)]).unwrap();
    engine.render_block();assert!(engine.render_block().iter().all(|f|(f[0]-0.375).abs()<0.00001));
    let prints=engine.take_prints();assert!(prints.contains("deliberately-missing-child-class"),"{prints}");assert!(prints.contains("couldn't create"),"{prints}");
}
#[cfg(feature="ext-else")]
#[test]
fn upstream_abs_pd_wrapper_starts_and_routes_stereo(){
    // abs.pd~ has signal outlets only, unlike pd~'s leading message outlet.
    let mut engine=Engine::new(48000).unwrap();
    let parent=b"#N canvas 0 0 500 400 12;#X obj 20 20 r control;#X obj 20 60 else/abs.pd~;#X obj 20 120 dac~;#X obj 220 20 sig~ 0.25;#X obj 320 20 sig~ 0.5;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 1;#X connect 3 0 1 0;#X connect 4 0 1 1;";
    let child=b"#N canvas 0 0 400 300 12;#X obj 20 20 adc~;#X obj 20 80 dac~;#X connect 0 0 1 0;#X connect 0 1 1 1;";
    engine.load_assets("parent.pd",&[("parent.pd",parent),("child.pd",child)]).unwrap();
    engine.message("control","start",&["child.pd".into()]).unwrap();
    engine.render_block();let block=engine.render_block();let prints=engine.take_prints();
    assert!(!prints.contains("error:"),"{prints}");
    assert!(block.iter().all(|f|(f[0]-0.25).abs()<0.00001&&(f[1]-0.5).abs()<0.00001),"{:?} {prints}",block[0]);
}
