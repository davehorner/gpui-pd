#![cfg(all(feature="native",feature="ext-cyclone",not(target_family="wasm")))]
use pd_runtime::{native::Engine,model::Patch,live::LiveDocument};
fn load(source:&str)->Engine{
    let mut engine=Engine::new(48000).unwrap();let mut patch=Patch::parse(source).unwrap();patch.ensure_ids(&mut 1);
    engine.editor_load(LiveDocument::new(&patch,false,true),&std::env::temp_dir()).unwrap();engine
}
#[test]
fn curated_cyclone_objects_register_together(){
    let names=["clip~ -0.5 0.5","delta~","minimum~ 0.5","maximum~ 0.5","average~ 64","lores~ 1000 0.5","svf~ 1000 0.5","split 10 20","minimum 5","maximum 5","peak","trough","togedge"];
    let mut source=String::from("#N canvas 0 0 600 600 12;");
    for name in names{source.push_str(&format!("#X obj 20 20 cyclone/{name};"));}
    let mut engine=load(&source);for _ in 0..50{engine.render_block();}
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn buffer_fill_normalize_clear_and_wave_read_use_live_samples(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 r buffer-control;#X obj 20 70 cyclone/buffer~ audio-buffer @samps 64;#X obj 260 20 sig~ 0.5;#X obj 260 70 cyclone/wave~ audio-buffer;#X obj 260 140 dac~;#X connect 0 0 1 0;#X connect 2 0 3 0;#X connect 3 0 4 0;");
    engine.message("buffer-control","fill",&[0.25.into()]).unwrap();
    engine.render_block();let frame=engine.render_block()[32];let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!((frame[0]-0.25).abs()<0.001,"{frame:?} {prints}");
    engine.message("buffer-control","normalize",&[0.5.into()]).unwrap();assert!((engine.render_block()[32][0]-0.5).abs()<0.001);
    engine.message("buffer-control","clear",&[]).unwrap();assert_eq!(engine.render_block()[32][0],0.);
}

#[test]
fn midi_format_and_parse_round_trip_note_on_and_off(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r notes;#X obj 20 60 cyclone/midiformat;#X obj 20 110 cyclone/midiparse;#X obj 20 170 print decoded;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    engine.message("notes","list",&[60.into(),100.into()]).unwrap();engine.message("notes","list",&[60.into(),0.into()]).unwrap();
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(prints.contains("decoded: 60 100")&&prints.contains("decoded: 60 0"),"{prints}");
}
#[test]
fn signal_clip_and_min_max_preserve_vanilla_classes(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 sig~ 0.8;#X obj 20 60 cyclone/clip~ -0.25 0.25;#X obj 20 100 cyclone/minimum~ 0.2;#X obj 20 140 cyclone/maximum~ 0.1;#X obj 20 180 clip~ -1 1;#X obj 20 220 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 4 0 5 0;");
    engine.render_block();let block=engine.render_block();assert!(block.iter().all(|frame|(frame[0]-0.2).abs()<0.00001));
    assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn control_split_routes_inside_and_outside_values(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 r input;#X obj 20 60 cyclone/split 10 20;#X obj 20 100 print inside;#X obj 200 100 print outside;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;");
    engine.take_prints();for value in [15,25]{engine.message("input","float",&[serde_json::json!(value)]).unwrap();}
    let prints=engine.take_prints();assert!(prints.contains("inside: 15"),"{prints}");assert!(prints.contains("outside: 25"),"{prints}");
}
#[test]
fn shared_snapshot_reports_signal_and_metadata_reports_version(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 sig~ 0.375;#X obj 20 60 cyclone/snapshot~ 1;#X obj 20 100 print sample;#X obj 220 20 r info;#X obj 220 60 cyclone;#X obj 220 100 print version;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 3 0 4 0;#X connect 4 0 5 0;");
    engine.take_prints();for _ in 0..30{engine.render_block();}
    engine.message("info","version",&[]).unwrap();let prints=engine.take_prints();
    assert!(prints.contains("sample: 0.375"),"{prints}");assert!(prints.contains("version: 0 9 6"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
}
#[test]
fn upstream_dsp_toggle_controls_the_embedded_engine(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 cyclone/dsponoff~;");
    let raw=engine.editor_gops().unwrap().unwrap();let views=pd_runtime::gop::View::parse(&raw).unwrap();
    let id=views.iter().flat_map(|v|&v.controls).find(|c|c.node.as_ref().and_then(|n|n.widget()).is_some_and(|w|w.name=="tgl")).unwrap().id;
    engine.message(&format!("__gpui_in_{id}"),"float",&[serde_json::json!(0)]).unwrap();assert!(!engine.dsp_active());
    engine.message(&format!("__gpui_in_{id}"),"float",&[serde_json::json!(1)]).unwrap();assert!(engine.dsp_active());
}
#[test]
fn cyclone_operator_and_vanilla_arithmetic_coexist(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.25;#X obj 20 60 cyclone/!-~ 1;#X obj 20 100 *~ 0.5;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    engine.render_block();assert!(engine.render_block().iter().all(|frame|(frame[0]-0.375).abs()<0.00001));
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}
#[test]
fn shared_signal_math_matches_reference_values_and_guards_domains(){
    let x=0.5f32;
    for (object,expected) in [
        ("acos~",x.acos()),("acosh~",0.),("asin~",x.asin()),("asinh~",x.asinh()),
        ("atan~",x.atan()),("atan2~ 1",x.atan2(1.)),("atanh~",x.atanh()),
        ("cosh~",x.cosh()),("cosx~",x.cos()),("sinh~",x.sinh()),
        ("sinx~",x.sin()),("tanh~",x.tanh()),("tanx~",x.tan()),
    ] {
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.5;#X obj 20 60 cyclone/{object};#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        engine.render_block();let block=engine.render_block();assert!(block.iter().all(|f|f[0].is_finite()&&(f[0]-expected).abs()<0.00001),"{object}: {:?}, expected {expected}",block[0]);
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{object}: {prints}");
    }
}
#[test]
fn shared_control_math_outputs_the_computed_value(){
    let x=0.5f32;
    for (object,input,expected) in [("asinh",x,x.asinh()),("acos",x,x.acos()),("asin",x,x.asin()),("acosh",1.,0.),("atanh",x,x.atanh()),("cosh",x,x.cosh()),("sinh",x,x.sinh()),("tanh",x,x.tanh())] {
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 r value;#X obj 20 60 cyclone/{object};#X obj 20 100 print answer;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        engine.take_prints();engine.message("value","float",&[serde_json::json!(input)]).unwrap();let prints=engine.take_prints();
        let value: f32=prints.lines().find_map(|l|l.strip_prefix("answer: ")).unwrap().parse().unwrap();assert!((value-expected).abs()<0.00001,"{object}: {value}, expected {expected}");
    }
}
#[test]
fn uzi_emits_ordered_count_and_completion(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r go;#X obj 20 60 cyclone/uzi 4;#X obj 20 100 print tick;#X obj 140 100 print done;#X obj 260 100 print count;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;#X connect 1 2 4 0;");
    engine.take_prints();engine.message("go","bang",&[]).unwrap();let prints=engine.take_prints();
    let counts=prints.lines().filter_map(|l|l.strip_prefix("count: ")).collect::<Vec<_>>();assert_eq!(counts,["1","2","3","4"]);
    assert_eq!(prints.matches("tick: bang").count(),4);assert_eq!(prints.matches("done: bang").count(),1);assert!(prints.find("done:").unwrap()>prints.find("count: 4").unwrap());
}
#[test]
fn train_period_and_duty_cycle_match_audio_rate(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 cyclone/train~ 10 0.25;#X obj 20 100 dac~;#X connect 0 0 1 0;");
    let mut high=0;for _ in 0..75{for frame in engine.render_block(){assert!(frame[0]==0.||frame[0]==1.);if frame[0]>0.{high+=1;}}}
    assert!((1198..=1202).contains(&high),"{high} high samples out of 4800");assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn prepend_preserves_long_lists_and_changes_prefix_without_output(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r input;#X obj 20 60 cyclone/prepend tagged;#X obj 20 100 print prefixed;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    engine.take_prints();let list=(0..64).map(|n|serde_json::json!(n)).collect::<Vec<_>>();engine.message("input","list",&list).unwrap();let prints=engine.take_prints();
    let output=prints.lines().find_map(|l|l.strip_prefix("prefixed: tagged ")).unwrap();let values=output.split_whitespace().collect::<Vec<_>>();assert_eq!(values.len(),64);assert_eq!(values[0],"0");assert_eq!(values[63],"63");
    engine.message("input","set",&[serde_json::json!("new"),serde_json::json!("head")]).unwrap();assert!(engine.take_prints().is_empty());
    engine.message("input","foo",&[serde_json::json!("bar"),serde_json::json!(7)]).unwrap();let prints=engine.take_prints();assert!(prints.contains("prefixed: new head foo bar 7"),"{prints}");
}

#[test]
fn accum_supports_both_help_names_and_cold_inlets(){
    for name in ["cyclone/accum", "accum"] {
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 r hot;#X obj 120 20 r add;#X obj 220 20 r mult;#X obj 20 60 {name} 4;#X obj 20 100 print total;#X connect 0 0 3 0;#X connect 1 0 3 1;#X connect 2 0 3 2;#X connect 3 0 4 0;"));
        assert!(!engine.take_prints().contains("error:"));
        engine.message("add","float",&[serde_json::json!(2)]).unwrap();
        engine.message("mult","float",&[serde_json::json!(3)]).unwrap();
        assert!(engine.take_prints().is_empty());
        engine.message("hot","bang",&[]).unwrap();assert!(engine.take_prints().contains("total: 18"));
        engine.message("hot","set",&[serde_json::json!(7)]).unwrap();assert!(engine.take_prints().is_empty());
        engine.message("hot","bang",&[]).unwrap();assert!(engine.take_prints().contains("total: 7"));
        engine.message("hot","float",&[serde_json::json!(5)]).unwrap();assert!(engine.take_prints().contains("total: 5"));
    }
}

#[test]
fn cartopol_outputs_magnitude_and_phase(){
    for (outlet,expected) in [(0,5.0f32),(1,4.0f32.atan2(3.0))] {
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 3;#X obj 120 20 sig~ 4;#X obj 20 60 cyclone/cartopol~;#X obj 20 100 dac~;#X connect 0 0 2 0;#X connect 1 0 2 1;#X connect 2 {outlet} 3 0;"));
        engine.render_block();assert!(engine.render_block().iter().all(|f|(f[0]-expected).abs()<0.00001));assert!(!engine.take_prints().contains("error:"));
    }
}

#[test]
fn expanded_cyclone_dsp_group_registers_and_runs(){
    for object in ["count~", "cycle~ 440", "triangle~", "scale~", "line~", "bitand~", "bitnot~", "bitor~", "bitshift~", "bitxor~", "atodb~", "slide~", "deltaclip~", "rampsmooth~"] {
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 cyclone/{object};#X obj 20 100 dac~;#X connect 0 0 1 0;"));
        // Raw bitwise modes may deliberately produce NaN bit patterns.
        for _ in 0..4{let block=engine.render_block();if !object.starts_with("bit"){assert!(block.iter().flatten().all(|f|f.is_finite()),"{object}");}}
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{object}: {prints}");
    }
}
#[test]
fn scale_and_amplitude_to_db_compute_expected_signals(){
    for (object,input,expected) in [("scale~ 0 1 -1 1",0.75f32,0.5f32),("atodb~",0.5,20.*0.5f32.log10())]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ {input};#X obj 20 60 cyclone/{object};#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        engine.render_block();assert!(engine.render_block().iter().all(|f|(f[0]-expected).abs()<0.0001));
    }
}
#[test]
fn cycle_generates_audio_at_requested_frequency(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 cyclone/cycle~ 440;#X obj 20 80 dac~;#X connect 0 0 1 0;");
    let mut crossings=0;let mut last=0.;let mut energy=0.;
    for _ in 0..750{for f in engine.render_block(){if f[0]>0.&&last<=0.{crossings+=1;}last=f[0];energy+=f[0]*f[0];}}
    assert!((439..=441).contains(&crossings),"{crossings}");assert!(energy>20000.&&energy<26000.);
}

#[test]
fn loadmess_load_order_set_and_bang_match_the_documented_interface(){
    let mut engine=load("#N canvas 0 0 500 400 12;#X obj 20 20 cyclone/loadmess delayed 2 @defer 1;#X obj 200 20 cyclone/loadmess immediate 1;#X obj 20 100 print order;#X obj 20 150 r command;#X connect 0 0 2 0;#X connect 1 0 2 0;#X connect 3 0 0 0;");
    let prints=engine.take_prints();assert!(prints.contains("order: immediate 1"),"{prints}");assert!(!prints.contains("order: delayed"));
    engine.render_block();assert!(engine.take_prints().contains("order: delayed 2"));
    engine.message("command","set",&[serde_json::json!("hello"),serde_json::json!(42)]).unwrap();assert!(engine.take_prints().is_empty());
    engine.message("command","bang",&[]).unwrap();assert!(engine.take_prints().contains("order: hello 42"));
}

#[test]
fn pak_has_hot_right_inlets_typed_values_and_silent_set(){
    for name in ["cyclone/pak","pak"]{
        let mut engine=load(&format!("#N canvas 0 0 500 400 12;#X obj 20 20 r left;#X obj 150 20 r right;#X obj 20 70 {name} i hello f;#X obj 20 120 print packed;#X connect 0 0 2 0;#X connect 1 0 2 1;#X connect 2 0 3 0;"));engine.take_prints();
        engine.message("right","symbol",&[serde_json::json!("world")]).unwrap();assert!(engine.take_prints().contains("packed: 0 world 0"));
        engine.message("left","list",&[serde_json::json!(2.9),serde_json::json!("pd"),serde_json::json!(0.75)]).unwrap();assert!(engine.take_prints().contains("packed: 2 pd 0.75"));
        engine.message("right","set",&[serde_json::json!("silent"),serde_json::json!(1.5)]).unwrap();assert!(engine.take_prints().is_empty());
        engine.message("left","bang",&[]).unwrap();assert!(engine.take_prints().contains("packed: 2 silent 1.5"));
    }
}

#[test]
fn active_follows_the_visible_canvas_and_window_activation(){
    let mut engine=load("#N canvas 0 0 500 400 12;#X obj 20 20 cyclone/active;#X obj 20 60 print root-focus;#N canvas 0 0 300 200 nested 0;#X obj 20 20 cyclone/active;#X obj 20 60 print child-focus;#X connect 0 0 1 0;#X restore 200 20 pd nested;#X connect 0 0 1 0;");engine.take_prints();
    engine.editor_focus(0,true);let prints=engine.take_prints();assert!(prints.contains("root-focus: 1"),"{prints}");assert!(!prints.contains("child-focus: 1"));
    engine.editor_focus(0,true);assert!(engine.take_prints().is_empty());
    // Preorder IDs: root active=1, print=2, subpatch=3.
    engine.editor_focus(3,true);let prints=engine.take_prints();assert!(prints.contains("root-focus: 0"),"{prints}");assert!(prints.contains("child-focus: 1"),"{prints}");
    engine.editor_focus(3,false);assert!(engine.take_prints().contains("child-focus: 0"));
    let mut other=load("#N canvas 0 0 200 200 12;#X obj 20 20 cyclone/active;#X obj 20 60 print other;#X connect 0 0 1 0;");other.take_prints();other.editor_focus(0,true);assert!(other.take_prints().contains("other: 1"));assert!(engine.take_prints().is_empty());
}
#[test]
fn gate_routes_messages_through_its_selected_outlet(){
    let mut engine=load("#N canvas 0 0 500 400 12;#X obj 20 20 r select;#X obj 160 20 r data;#X obj 20 60 cyclone/gate 2 1;#X obj 20 100 print first;#X obj 160 100 print second;#X connect 0 0 2 0;#X connect 1 0 2 1;#X connect 2 0 3 0;#X connect 2 1 4 0;");engine.take_prints();
    engine.message("data","float",&[serde_json::json!(7)]).unwrap();assert!(engine.take_prints().contains("first: 7"));
    engine.message("select","float",&[serde_json::json!(2)]).unwrap();engine.message("data","hello",&[serde_json::json!(42)]).unwrap();assert!(engine.take_prints().contains("second: hello 42"));
    engine.message("select","float",&[serde_json::json!(0)]).unwrap();engine.message("data","bang",&[]).unwrap();assert!(engine.take_prints().is_empty());
}

#[test]
fn signal_gate_and_selector_route_live_audio(){
    for (object,expected) in [("gate~ 2 1",[[0.,0.],[0.25,0.],[0.,0.25]]),("selector~ 2 1",[[0.,0.],[0.25,0.],[0.75,0.]])]{
        let source=if object.starts_with("gate") {format!("#N canvas 0 0 500 400 12;#X obj 20 20 r select;#X obj 20 60 cyclone/{object};#X obj 220 20 sig~ 0.25;#X obj 20 120 dac~;#X connect 0 0 1 0;#X connect 2 0 1 1;#X connect 1 0 3 0;#X connect 1 1 3 1;")}else{format!("#N canvas 0 0 500 400 12;#X obj 20 20 r select;#X obj 20 60 cyclone/{object};#X obj 220 20 sig~ 0.25;#X obj 320 20 sig~ 0.75;#X obj 20 120 dac~;#X connect 0 0 1 0;#X connect 2 0 1 1;#X connect 3 0 1 2;#X connect 1 0 4 0;")};
        let mut engine=load(&source);
        for select in [1,2,0,1]{engine.message("select","float",&[serde_json::json!(select)]).unwrap();engine.render_block();let block=engine.render_block();assert!(block.iter().all(|f|(f[0]-expected[select][0]).abs()<0.00001&&(f[1]-expected[select][1]).abs()<0.00001),"{object}, selection {select}: {:?}",block[0]);}
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
    }
}

#[test]
fn upstream_tosymbol_and_unjoin_preserve_lists_and_order(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 r words;#X obj 20 60 cyclone/tosymbol;#X obj 20 100 print joined;#X obj 260 20 r numbers;#X obj 260 60 cyclone/unjoin 2;#X obj 260 100 print first;#X obj 400 100 print second;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 3 0 4 0;#X connect 4 0 5 0;#X connect 4 1 6 0;");
    engine.message("words","list",&["hello".into(),"world".into()]).unwrap();
    engine.message("numbers","list",&[10.into(),20.into()]).unwrap();
    let prints=engine.take_prints();assert!(prints.contains(r"joined: symbol hello\ world"),"{prints}");assert!(prints.contains("first: 10")&&prints.contains("second: 20"),"{prints}");
    assert!(prints.find("second: 20")<prints.find("first: 10"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
}
#[test]
fn upstream_index_reads_named_buffer_samples(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r buffer-control;#X obj 20 60 cyclone/buffer~ lookup-buffer @samps 64;#X obj 240 20 sig~ 10;#X obj 240 60 cyclone/index~ lookup-buffer;#X obj 240 100 dac~;#X connect 0 0 1 0;#X connect 2 0 3 0;#X connect 3 0 4 0;");
    engine.message("buffer-control","fill",&[0.375.into()]).unwrap();engine.render_block();
    assert!(engine.render_block().iter().all(|frame|(frame[0]-0.375).abs()<0.0001));assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn upstream_decibel_conversion_and_sample_hold_follow_signal_inputs(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ -6.0206;#X obj 20 60 cyclone/dbtoa~;#X obj 20 100 cyclone/sah~ 0.5;#X obj 240 20 r gate;#X obj 240 60 sig~;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 3 0 4 0;#X connect 4 0 2 1;#X connect 2 0 5 0;");
    engine.render_block();engine.message("gate","float",&[1.into()]).unwrap();engine.render_block();
    assert!(engine.render_block().iter().all(|frame|(frame[0]-0.5).abs()<0.0001));assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn usage_scale_and_peek_read_and_write_named_buffer(){
 let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 cyclone/buffer~ usage-buffer @samps 64;#X obj 20 60 r index;#X obj 20 100 cyclone/peek~ usage-buffer;#X obj 20 140 print sample;#X obj 260 20 r value;#X obj 260 60 cyclone/scale 0 127 0 1;#X obj 260 100 print scaled;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 4 0 5 0;#X connect 5 0 6 0;");
 engine.message("index","value",&[0.375.into()]).unwrap();engine.message("index","float",&[10.into()]).unwrap();engine.message("index","float",&[10.into()]).unwrap();
 engine.message("value","float",&[63.5.into()]).unwrap();let prints=engine.take_prints();assert!(prints.contains("sample: 0.375")&&prints.contains("scaled: 0.5"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn usage_play_reads_audio_at_signal_controlled_millisecond_position(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r buffer-control;#X obj 20 60 cyclone/buffer~ play-buffer @samps 128;#X obj 240 20 sig~ 1;#X obj 240 60 cyclone/play~ play-buffer;#X obj 240 100 dac~;#X connect 0 0 1 0;#X connect 2 0 3 0;#X connect 3 0 4 0;");
 engine.message("buffer-control","fill",&[0.25.into()]).unwrap();engine.render_block();assert!(engine.render_block().iter().all(|f|(f[0]-0.25).abs()<0.0001));assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn rand_signal_is_bounded_varies_and_holds_at_zero_rate(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r rate;#X obj 20 60 sig~ 1000;#X obj 20 100 cyclone/rand~;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;");
 let mut samples=vec![];for _ in 0..30{samples.extend(engine.render_block().iter().map(|f|f[0]));}assert!(samples.iter().all(|v|v.is_finite()&&v.abs()<=1.001));assert!(samples.windows(2).any(|w|(w[0]-w[1]).abs()>0.0001));engine.message("rate","float",&[0.into()]).unwrap();engine.render_block();let block=engine.render_block();assert!(block.iter().all(|f|(f[0]-block[0][0]).abs()<0.0001));assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn counter_wraps_and_mean_reports_count_and_reset(){
 let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 r tick;#X obj 20 60 cyclone/counter 0 2;#X obj 20 100 print count;#X obj 240 20 r numbers;#X obj 240 60 cyclone/mean;#X obj 240 100 print mean;#X obj 380 100 print size;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 3 0 4 0;#X connect 4 0 5 0;#X connect 4 1 6 0;");
 for _ in 0..4{engine.message("tick","bang",&[]).unwrap();}let prints=engine.take_prints();let counts=prints.lines().filter(|l|l.starts_with("count:")).collect::<Vec<_>>();assert_eq!(counts,["count: 0","count: 1","count: 2","count: 0"]);
 engine.message("numbers","list",&[2.into(),4.into(),6.into()]).unwrap();let prints=engine.take_prints();assert!(prints.contains("mean: 4")&&prints.contains("size: 3"),"{prints}");engine.message("numbers","clear",&[]).unwrap();engine.message("numbers","float",&[10.into()]).unwrap();let prints=engine.take_prints();assert!(prints.contains("mean: 10")&&prints.contains("size: 1"),"{prints}");
}
#[test]
fn delay_is_sample_accurate_and_poke_writes_named_buffers(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ 1;#X obj 20 60 cyclone/delay~ 64 4;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");let block=engine.render_block();assert!(block[..4].iter().all(|f|f[0]==0.));assert!(block[4..].iter().all(|f|f[0]==1.));assert!(!engine.take_prints().contains("error:"));
 let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 cyclone/buffer~ poke-buffer @samps 64;#X obj 20 60 sig~ 0.375;#X obj 180 60 sig~ 10;#X obj 20 100 cyclone/poke~ poke-buffer;#X obj 280 100 cyclone/index~ poke-buffer;#X obj 280 140 dac~;#X connect 1 0 3 0;#X connect 2 0 3 1;#X connect 2 0 4 0;#X connect 4 0 5 0;");for _ in 0..4{engine.render_block();}assert!(engine.render_block().iter().all(|f|(f[0]-0.375).abs()<0.0001));assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn unchanged_counter_help_bare_name_counts(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r tick;#X obj 20 60 counter 0 2;#X obj 20 100 print bare;#X connect 0 0 1 0;#X connect 1 0 2 0;");for _ in 0..4{engine.message("tick","bang",&[]).unwrap();}let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert_eq!(prints.lines().filter(|l|l.starts_with("bare:")).collect::<Vec<_>>(),["bare: 0","bare: 1","bare: 2","bare: 0"]);
}
