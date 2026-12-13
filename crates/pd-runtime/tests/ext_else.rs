#![cfg(all(feature="native",feature="ext-else",not(target_family="wasm")))]
use pd_runtime::{native::Engine,model::Patch,live::LiveDocument};

fn load(source:&str)->Engine{
    let mut engine=Engine::new(48000).unwrap();let mut patch=Patch::parse(source).unwrap();patch.ensure_ids(&mut 1);
    engine.editor_load(LiveDocument::new(&patch,false,true),&std::env::temp_dir()).unwrap();engine
}
fn energy(engine:&mut Engine,blocks:usize)->f64{
    let mut energy=0.;for _ in 0..blocks{for frame in engine.render_block(){for value in frame{assert!(value.is_finite());energy+=(value as f64).powi(2);}}}energy
}
#[test]
fn local_pad_abstraction_wins_over_preloaded_else_pad_in_clone(){
    let main=b"#N canvas 0 0 500 300 12;#X obj 20 20 clone -s 1 pad 2;#X obj 20 100 dac~;#X obj 200 20 else/pad 50 75;#X connect 0 0 1 0;#X connect 0 0 1 1;";
    let voice=b"#N canvas 0 0 200 200 12;#X obj 20 20 sig~ 0.125;#X obj 20 60 outlet~;#X connect 0 0 1 0;";
    let mut engine=Engine::new(48000).unwrap();
    engine.load_assets("main.pd",&[("main.pd",main),("pad.pd",voice)]).unwrap();
    assert!(energy(&mut engine,8)>0.01,"local clone voice must produce audio");
    let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
}
#[test]
fn bassdrum_and_bd_alias_generate_both_drum_models(){
    for name in ["bassdrum~","bd~"]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 r hit;#X obj 20 60 else/float2imp~;#X obj 20 100 else/{name};#X obj 20 150 dac~;#X obj 200 20 r params;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 2 0 3 1;#X connect 4 0 2 0;"));
        for mode in [0.,1.]{
            engine.message("params","mode",&[serde_json::json!(mode)]).unwrap();
            engine.message("hit","float",&[serde_json::json!(1)]).unwrap();
            assert!(energy(&mut engine,160)>0.001,"{name} mode {mode}");
        }
        let logs=engine.take_prints();assert!(!logs.contains("couldn't create"),"{logs}");assert!(!logs.contains("error:"),"{logs}");
    }
}
#[test]
fn plaits_models_render_through_the_namespaced_class(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 else/plaits~;#X obj 20 150 dac~;#X obj 200 20 r params;#X connect 0 0 1 0;#X connect 0 1 1 1;#X connect 2 0 0 0;");
    for model in [0,2,7]{
        engine.message("params","model",&[serde_json::json!(model)]).unwrap();
        assert!(energy(&mut engine,160)>0.001,"Plaits model {model}");
    }
    let logs=engine.take_prints();assert!(!logs.contains("couldn't create"),"{logs}");assert!(!logs.contains("error:"),"{logs}");
}
#[test]
fn quantizer_multichannel_audio_and_step_broadcast_are_independent(){
    for (step,expected) in [("0.2",[0.4,-0.2]),("0.25 0.1",[0.5,-0.3])]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.49 -0.26;#X obj 180 20 sig~ {step};#X obj 20 60 else/quantizer~;#X obj 20 100 snake~ out 2;#X obj 20 150 dac~;#X connect 0 0 2 0;#X connect 1 0 2 1;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 3 1 4 1;"));
        engine.render_block();for frame in engine.render_block(){for ch in 0..2{assert!((frame[ch]-expected[ch]).abs()<0.0001,"step {step}: {frame:?}");}}
        let logs=engine.take_prints();assert!(!logs.contains("error:"),"{logs}");assert!(!logs.contains("can't take multichannel"),"{logs}");
    }
}
#[test]
fn quad_oscillator_creates_bare_and_namespaced_multichannel_voices(){
    for name in ["quad~","else/quad~"]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 {name} -mc 440 660;#X obj 20 80 snake~ out 2;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 1;"));
        let(mut power,mut difference)=([0.;2],0.);
        for _ in 0..160{for frame in engine.render_block(){for ch in 0..2{assert!(frame[ch].is_finite());power[ch]+=frame[ch].powi(2);}difference+=(frame[0]-frame[1]).abs();}}
        assert!(power[0]>0.001&&power[1]>0.001&&difference>0.1,"{name}: {power:?}, difference {difference}");
        let logs=engine.take_prints();assert!(!logs.contains("couldn't create")&&!logs.contains("error:"),"{logs}");
    }
}
#[test]
fn output_sums_multichannel_inlets_before_stereo_routing(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 osc~ 440;#X obj 150 20 osc~ 660;#X obj 20 60 snake~ in 2;#X obj 20 110 else/out~;#X connect 0 0 2 0;#X connect 1 0 2 1;#X connect 2 0 3 0;");
    engine.editor_output_level(0.5);
    assert!(energy(&mut engine,200)>0.001);
    engine.editor_output_level(0.);energy(&mut engine,500);
    assert!(energy(&mut engine,40)<0.000001);
    let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
}
#[test]
fn pad_pointer_events_and_live_geometry_reach_original_wires(){
    for name in ["pad","else/pad"]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 {name} 50 75;#X obj 20 120 print pad-events;#X connect 0 0 1 0;"));
        engine.message("__gpui_in_1","_gpui_pointer",&[serde_json::json!(0),serde_json::json!(12),serde_json::json!(60)]).unwrap();
        engine.message("__gpui_in_1","_gpui_pointer",&[serde_json::json!(1),serde_json::json!(20),serde_json::json!(55)]).unwrap();
        engine.message("__gpui_in_1","_gpui_pointer",&[serde_json::json!(2),serde_json::json!(20),serde_json::json!(55)]).unwrap();
        let logs=engine.take_prints();
        for line in ["pad-events: click 1","pad-events: 12 60","pad-events: 20 55","pad-events: click 0"]{assert!(logs.contains(line),"{name}: missing {line}: {logs}");}
        assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
        engine.message("__gpui_in_1","dim",&[serde_json::json!(100),serde_json::json!(150)]).unwrap();
        engine.message("__gpui_in_1","color",&[serde_json::json!("#112233")]).unwrap();
        engine.message("__gpui_in_1","transparent",&[serde_json::json!(1)]).unwrap();
        engine.message("__gpui_in_1","theme",&[serde_json::json!(0)]).unwrap();
        let raw=engine.editor_view(0).unwrap();assert!(raw.contains("100 150"),"{raw}");
        assert!(!engine.take_prints().contains("error:"));
    }
}
#[test]
fn namespaced_oscillator_and_else_output_gain_are_live(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 30 30 else/sine~ 440;#X obj 30 100 else/out~;#X connect 0 0 1 0;#X connect 0 0 1 1;");
    engine.editor_output_level(0.5);assert!(energy(&mut engine,100)>0.001);
    engine.editor_output_level(0.);energy(&mut engine,500);assert!(energy(&mut engine,50)<0.000001);
    assert!(!engine.take_prints().contains("couldn't create"));
}
#[test]
fn keyboard_note_on_and_off_drive_the_original_patch_wires(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 30 20 r notes;#X obj 30 60 else/keyboard 17 80 2 3 0 0 empty empty;#X obj 30 160 unpack f f;#X obj 30 200 mtof;#X obj 30 240 osc~;#X obj 180 200 / 127;#X obj 30 280 *~;#X obj 30 320 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 2 1 5 0;#X connect 5 0 6 1;#X connect 4 0 6 0;#X connect 6 0 7 0;");
    engine.message("notes","on",&[serde_json::json!(60)]).unwrap();assert!(energy(&mut engine,100)>1.);
    engine.message("notes","off",&[serde_json::json!(60)]).unwrap();energy(&mut engine,10);assert!(energy(&mut engine,20)<0.000001);
}
#[test]
fn keyboard_snapshots_track_all_playing_notes_in_root_and_gop(){
    let keyboard="#X obj 20 20 r notes;#X obj 100 100 else/keyboard 17 80 4 2 0 0 empty empty;#X connect 0 0 1 0;";
    for gop in [false,true]{
        let source=if gop{format!("#N canvas 0 0 600 300 12;#N canvas 0 0 600 300 keys 0;{keyboard}#X coords 0 -1 1 1 476 80 2 100 100;#X restore 20 20 pd keys;")}else{format!("#N canvas 0 0 600 300 12;{keyboard}")};
        let mut engine=load(&source);let _=engine.editor_gops().unwrap();
        for note in [60,61,64,67]{engine.message("notes","list",&[note.into(),100.into()]).unwrap();}
        let arrays=engine.editor_arrays();let notes=&arrays.iter().find(|(_,v)|v.len()==128).expect("keyboard state").1;
        for note in [60,61,64,67]{assert_eq!(notes[note],1.);}
        assert_eq!(notes.iter().filter(|v|**v!=0.).count(),4);
        engine.message("notes","list",&[61.into(),0.into()]).unwrap();
        let arrays=engine.editor_arrays();let notes=&arrays.iter().find(|(_,v)|v.len()==128).unwrap().1;assert_eq!(notes[61],0.);assert_eq!(notes[64],1.);
        engine.message("notes","off",&[60.into(),64.into(),67.into()]).unwrap();
        assert!(engine.editor_arrays().iter().find(|(_,v)|v.len()==128).unwrap().1.iter().all(|v|*v==0.));
        let logs=engine.take_prints();assert!(!logs.contains("error:"),"{logs}");
    }
}
#[test]
fn permissive_pluck_replacement_responds_to_signal_triggers(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 30 20 r hit;#X msg 30 60 1 0 \\, 0 1;#X obj 30 100 vline~;#X obj 30 160 else/pluck~ 220 1000 6000;#X obj 30 220 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 1;#X connect 3 0 4 0;");
    engine.message("hit","bang",&[]).unwrap();assert!(energy(&mut engine,200)>0.1);
}

fn views(engine:&mut Engine)->Vec<pd_runtime::gop::View>{
    let raw=engine.editor_gops().unwrap().expect("changed GOP snapshot");
    pd_runtime::gop::View::parse(&raw).unwrap_or_else(|error|panic!("{error}: {raw}"))
}
#[test]
fn display_labels_resize_live_and_snapshots_settle(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 30 20 r value;#X obj 30 70 else/display;#X connect 0 0 1 0;");
    energy(&mut engine,100);let initial=views(&mut engine);assert!(!initial.is_empty());
    for value in [123.25,1.,123456.,-42.5,123.25]{
        engine.message("value","float",&[serde_json::json!(value)]).unwrap();energy(&mut engine,200);
        let updated=views(&mut engine);let text=serde_json::to_string(&updated).unwrap();assert!(text.contains(&value.to_string()),"{text}");
        assert!(engine.editor_gops().unwrap().is_none(),"unchanged display should not redraw");
    }
    assert!(!engine.take_prints().contains("couldn't create"));
}
#[test]
fn graph_and_meter_follow_signal_and_gop_gain_changes_audio(){
    let mut engine=load("#N canvas 0 0 700 500 12;#X obj 20 20 osc~ 440;#X obj 20 70 else/gain~;#X obj 20 200 else/graph~ 256 10;#X obj 260 200 else/meter~;#X obj 20 400 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 0 3 0;#X connect 1 0 4 0;");
    energy(&mut engine,100);let graphs=views(&mut engine);
    let slider=graphs.iter().flat_map(|v|&v.controls).find(|c|c.node.as_ref().and_then(|n|n.widget()).is_some_and(|w|w.name=="vsl")).expect("gain slider");
    let id=slider.id;engine.message(&format!("__gpui_in_{id}"),"float",&[serde_json::json!(1.)]).unwrap();let loud=energy(&mut engine,200);assert!(loud>1.,"{loud}");
    let _=engine.editor_gops().unwrap();assert!(engine.editor_arrays().iter().any(|(_,a)|a.iter().any(|v|v.abs()>0.1)),"live graph samples");
    let meter=graphs.iter().flat_map(|v|&v.controls).find(|c|c.flags&4!=0).expect("meter");assert!(engine.editor_feedback().iter().any(|(id,v)|id==&meter.id.to_string()&&*v > -20.),"meter feedback");
    engine.message(&format!("__gpui_in_{id}"),"float",&[serde_json::json!(0.)]).unwrap();energy(&mut engine,100);assert!(energy(&mut engine,30)<0.000001);
}

#[test]
fn keyboard_velocity_list_and_release_work_through_editor_alias(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 30 60 else/keyboard 17 80 2 3 0 0 empty empty;#X obj 30 160 unpack f f;#X obj 30 200 mtof;#X obj 30 240 osc~;#X obj 180 200 / 127;#X obj 30 280 *~;#X obj 30 320 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 1 1 4 0;#X connect 4 0 5 1;#X connect 3 0 5 0;#X connect 5 0 6 0;");
    engine.message("__gpui_in_1","list",&[serde_json::json!(60),serde_json::json!(32)]).unwrap();let quiet=energy(&mut engine,100);
    engine.message("__gpui_in_1","list",&[serde_json::json!(60),serde_json::json!(127)]).unwrap();let loud=energy(&mut engine,100);assert!(loud>quiet*10.);
    engine.message("__gpui_in_1","off",&[serde_json::json!(60)]).unwrap();energy(&mut engine,10);assert_eq!(energy(&mut engine,20),0.);
}

#[test]
fn patch_dsp_control_reports_actual_state_and_can_resume(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 30 30 else/setdsp~;");
    let graphs=views(&mut engine);let toggle=graphs.iter().flat_map(|v|&v.controls).find(|c|c.node.as_ref().and_then(|n|n.widget()).is_some_and(|w|w.name=="tgl")).unwrap().id;
    engine.message(&format!("__gpui_in_{toggle}"),"float",&[serde_json::json!(0)]).unwrap();assert!(!engine.dsp_active());
    engine.set_dsp(true).unwrap();assert!(engine.dsp_active());
}

#[test]
fn scope_and_spectrograph_capture_live_signal_without_tk() {
    for display in ["else/scope~", "else/spectrograph~"] {
        let mut engine=load(&format!("#N canvas 0 0 700 500 12;#X obj 20 20 osc~ 1000;#X obj 20 100 {display};#X connect 0 0 1 0;"));
        let _=views(&mut engine);
        energy(&mut engine,1500);
        let _=engine.editor_gops().unwrap();
        let arrays=engine.editor_arrays();
        assert!(!arrays.is_empty(),"{display}: no display samples");
        assert!(arrays.iter().all(|(_,a)|a.iter().all(|v|v.is_finite())),"{display}: nonfinite");
        assert!(arrays.iter().any(|(_,a)|a.iter().skip(1).any(|v|v.abs()>0.1)),"{display}: empty capture {arrays:?}");
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{display}: {prints}");
    }
}

#[test]
fn scope_distinguishes_left_right_and_xy_inputs() {
    for (connections,mode) in [("#X connect 0 0 2 0;",1.),("#X connect 1 0 2 1;",2.),("#X connect 0 0 2 0;#X connect 1 0 2 1;",3.)] {
        let mut engine=load(&format!("#N canvas 0 0 700 500 12;#X obj 20 20 osc~ 440;#X obj 200 20 osc~ 660;#X obj 20 100 else/scope~;{connections}"));
        energy(&mut engine,1000);
        let arrays=engine.editor_arrays();let capture=&arrays.iter().find(|(id,_)|id=="3").unwrap().1;
        assert_eq!(capture[0],mode);
        for offset in if mode==3.{vec![1,2]}else if mode==2.{vec![2]}else{vec![1]} {
            assert!(capture.iter().skip(offset).step_by(2).any(|v|v.abs()>0.5),"mode {mode}, channel {offset}");
        }
    }
}

#[test]
fn spectrograph_tracks_frequency_changes_in_its_live_array() {
    let mut engine=load("#N canvas 0 0 700 500 12;#X obj 20 20 r hz;#X obj 20 60 osc~ 1000;#X obj 20 100 else/spectrograph~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    let _=views(&mut engine);energy(&mut engine,1500);
    let first=engine.editor_arrays();
    engine.message("hz","float",&[serde_json::json!(4000.)]).unwrap();energy(&mut engine,1500);
    let second=engine.editor_arrays();
    let peak=|a:&Vec<f32>|a.iter().enumerate().max_by(|(_,a),(_,b)|a.total_cmp(b)).unwrap().0;
    assert!(first.iter().any(|(id,a)|second.iter().any(|(other,b)|id==other&&peak(a)!=peak(b))),"spectral peak did not move");
}

#[test]
fn numbox_signal_monitor_tracks_its_input() {
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r level;#X obj 20 60 sig~ 0.25;#X obj 20 100 else/numbox~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    for expected in [0.25,0.75,-0.5] {
        engine.message("level","float",&[serde_json::json!(expected)]).unwrap();energy(&mut engine,300);let _=engine.editor_gops().unwrap();
        assert!(engine.editor_feedback().iter().any(|(id,value)|id=="3"&&(*value-expected).abs()<0.0001),"numbox~ did not follow {expected}");
    }
    assert!(!engine.take_prints().contains("couldn't create"));
}
#[test]
fn multichannel_white_and_brown_generators_use_independent_seeded_random(){
    for object in ["white~ -seed 42 -ch 2","brown~ -seed 42 -ch 2"]{
        let source=format!("#N canvas 0 0 500 400 12;#X obj 20 20 else/{object};#X obj 20 80 else/unmerge~ 1;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 1;");
        let mut a=load(&source);let mut b=load(&source);
        let first=a.render_block();let second=b.render_block();assert_eq!(first,second,"{object}: explicit seed must repeat");
        assert!(first.iter().flatten().all(|v|v.is_finite()&&v.abs()<=1.));
        assert!(first.iter().any(|v|v[0]!=v[1]),"independent channels");
        assert!(first.iter().flatten().any(|v|v.abs()>0.01));
        assert!(!a.take_prints().contains("error:"));
    }
}
#[test]
fn modern_imp_alias_produces_periodic_signal_triggers(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 else/imp~ 1000;#X obj 20 80 dac~;#X connect 0 0 1 0;");
    let mut hits=0;
    for _ in 0..75{for frame in engine.render_block(){assert!(frame[0]==0.||frame[0]==1.);if frame[0]>0.{hits+=1;}}}
    assert!((99..=101).contains(&hits),"{hits}");assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn signal_rescale_maps_the_configured_input_range(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r value;#X obj 20 60 sig~;#X obj 20 100 else/rescale~ -in 0 1 10 20;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    for (input,expected) in [(0.,10.),(0.25,12.5),(1.,20.)]{engine.message("value","float",&[serde_json::json!(input)]).unwrap();engine.render_block();assert!(engine.render_block().iter().all(|frame|(frame[0]-expected).abs()<0.00001));}
    assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn dust_density_zero_is_silent_and_seeded_density_generates_finite_pulses(){
    for density in [0,24000]{
        let source=format!("#N canvas 0 0 400 300 12;#X obj 20 20 else/dust~ -seed 42 {density};#X obj 20 80 dac~;#X connect 0 0 1 0;");
        let mut a=load(&source);let mut b=load(&source);let first=a.render_block();assert_eq!(first,b.render_block());
        assert!(first.iter().all(|f|f[0].is_finite()&&f[0]>=0.&&f[0]<=1.));
        if density==0{assert!(first.iter().all(|f|f[0]==0.));}else{assert!(first.iter().any(|f|f[0]>0.));}
        assert!(!a.take_prints().contains("error:"));
    }
}
#[test]
fn bandlimited_saw_tracks_frequency_without_invalid_samples(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r hz;#X obj 20 60 else/bl.saw~ 1000;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    for hz in [1000i32,2000]{
        engine.message("hz","float",&[serde_json::json!(hz)]).unwrap();energy(&mut engine,100);
        let mut samples=vec![];
        for _ in 0..75{for frame in engine.render_block(){let value=frame[0];assert!(value.is_finite()&&value.abs()<4.);samples.push(value);}}
        let magnitude=|frequency:f64|{let (re,im)=samples.iter().enumerate().fold((0.,0.),|(re,im),(i,v)|{let phase=std::f64::consts::TAU*frequency*i as f64/48000.;(re+*v as f64*phase.cos(),im+*v as f64*phase.sin())});re.hypot(im)};
        let fundamental=magnitude(hz as f64);
        assert!(fundamental>samples.len() as f64*0.1,"{hz} Hz fundamental: {fundamental}");
        assert!(fundamental>magnitude(hz as f64*0.5)*10.,"incorrect subharmonic");
        assert!(fundamental>magnitude(hz as f64*2.)*1.3,"fundamental should dominate second harmonic");
    }
    assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn adsr_gate_reaches_sustain_and_releases_to_silence(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r gate;#X obj 20 60 else/adsr~ -lin 10 20 0.5 30;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    engine.message("gate","gate",&[serde_json::json!(1.)]).unwrap();assert!(energy(&mut engine,40)>1.);
    assert!(engine.render_block().iter().all(|f|(f[0]-0.5).abs()<0.01));
    engine.message("gate","gate",&[serde_json::json!(0.)]).unwrap();energy(&mut engine,40);
    assert!(energy(&mut engine,10)<0.000001);assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn resonant_filter_rejects_dc_and_bypass_preserves_input(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.5;#X obj 20 60 else/resonant~ 1000 100;#X obj 160 20 r filter;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 2 0 1 0;#X connect 1 0 3 0;");
    energy(&mut engine,1000);assert!(energy(&mut engine,20)<0.001);
    engine.message("filter","bypass",&[serde_json::json!(1)]).unwrap();engine.render_block();assert!(engine.render_block().iter().all(|f|(f[0]-0.5).abs()<0.00001));
    assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn random_pulse_seed_and_width_preserve_signal_shape(){
    let source="#N canvas 0 0 400 300 12;#X obj 20 20 else/randpulse~ -seed 42 480 0.25;#X obj 20 80 dac~;#X connect 0 0 1 0;";
    let mut a=load(source);let mut b=load(source);let mut active=0;let mut total=0;
    for _ in 0..100{let first=a.render_block();assert_eq!(first,b.render_block());for frame in first{assert!(frame[0].is_finite()&&frame[0].abs()<=1.);total+=1;if frame[0]!=0.{active+=1;}}}
    let duty=active as f32/total as f32;assert!((duty-0.25).abs()<0.02,"{duty}");assert!(!a.take_prints().contains("error:"));
}

#[test]
fn above_processes_multichannel_crossings_and_zerocross_registers(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 osc~ 300;#X obj 120 20 osc~ 600;#X obj 20 60 snake~ in 2;#X obj 20 100 else/above~;#X obj 20 140 dac~ 1 2;#X obj 240 20 osc~ 440;#X obj 240 60 else/zerocross~;#X connect 0 0 2 0;#X connect 1 0 2 1;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 5 0 6 0;");
    let mut sum=[0f32;2];for _ in 0..100{for frame in engine.render_block(){for i in 0..2{assert!(frame[i].is_finite());sum[i]+=frame[i];}}}
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
    assert!(sum[0]>10. && sum[1]>sum[0]*1.8,"{sum:?} {prints}");
}

#[test]
fn above_abstraction_emits_only_on_threshold_transitions(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r value;#X obj 20 60 else/above 64;#X obj 20 100 print rising;#X obj 180 100 print falling;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;");
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
    for value in [65,66,64,63,65]{engine.message("value","float",&[serde_json::json!(value)]).unwrap();}
    let prints=engine.take_prints();assert_eq!(prints.matches("rising: bang").count(),2,"{prints}");assert_eq!(prints.matches("falling: bang").count(),1,"{prints}");
}

#[test]
fn sendmidi_forwards_note_messages(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 else/sendmidi;#X obj 20 60 print midi;#X connect 0 0 1 0;");
    assert!(!engine.take_prints().contains("error:"));
    engine.message("#notein","list",&[serde_json::json!(60),serde_json::json!(100),serde_json::json!(1)]).unwrap();
    let prints=engine.take_prints();assert!(prints.contains("midi: #notein 60 100 1"),"{prints}");
}

#[test]
fn display_accepts_modern_options_updates_gop_and_passes_messages(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r value;#X obj 20 60 else/display -fontsize 18 -bgcolor #112233 -fgcolor #ffffff -hidesel;#X obj 20 120 print shown;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    engine.message("value","hello",&[serde_json::json!(42)]).unwrap();
    let prints=engine.take_prints();assert!(prints.contains("shown: hello 42"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
    let raw=engine.editor_gops().unwrap().unwrap();assert!(raw.contains("hello"),"{raw}");
}
#[test]
fn modern_sine_and_impulse_accept_multichannel_inputs(){
    for object in ["sine~","impulse~"]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 300 600;#X obj 20 60 else/{object};#X obj 20 100 dac~ 1 2;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        let mut sum=[0.;2];for _ in 0..100{for f in engine.render_block(){for i in 0..2{assert!(f[i].is_finite());sum[i]+=f[i]*f[i];}}}
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(sum.iter().all(|v|*v>10.),"{object}: {sum:?}");
    }
}

#[test]
fn new_lowpass_and_triggered_random_sources_produce_valid_audio(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.25;#X obj 20 60 else/lowpass~ 1000 0.707;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    energy(&mut engine,100);assert!(engine.render_block().iter().all(|f|(f[0]-0.25).abs()<0.001));assert!(!engine.take_prints().contains("error:"));
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 else/impulse~ 600;#X obj 20 60 else/rand.f~ -0.5 0.5;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    let mut sum=0.;for _ in 0..100{for f in engine.render_block(){assert!(f[0].is_finite()&&f[0].abs()<=0.5);sum+=f[0].abs();}}assert!(sum>1.);assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn signal_add_accumulates_and_resets_with_default_and_initial_value(){
    for initial in [0,10]{
        let object=if initial==0{"else/add~".to_string()}else{format!("else/add~ {initial}")};
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 r command;#X obj 200 20 sig~ 1;#X obj 20 70 {object};#X obj 20 130 dac~;#X connect 0 0 2 0;#X connect 1 0 2 0;#X connect 2 0 3 0;"));
        let block=engine.render_block();for(i,f)in block.iter().enumerate(){assert_eq!(f[0],initial as f32+i as f32+1.);}
        engine.message("command","set",&[serde_json::json!(20)]).unwrap();assert_eq!(engine.render_block()[0][0],initial as f32+65.);
        engine.message("command","bang",&[]).unwrap();assert_eq!(engine.render_block()[0][0],21.);
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
    }
}
#[test]
fn signal_add_accumulates_channels_independently(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 1 2;#X obj 20 70 else/add~;#X obj 20 130 dac~ 1 2;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    let block=engine.render_block();for(i,f)in block.iter().enumerate(){assert_eq!(*f,[(i+1) as f32,((i+1)*2) as f32]);}
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn multichannel_vu_measures_power_without_phase_cancellation(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.5 -0.5;#X obj 20 70 else/vu~ 1024 512;#X obj 20 130 print rms;#X obj 180 130 print peak;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;");
    energy(&mut engine,80);let prints=engine.take_prints();
    assert!(!prints.contains("error:"),"{prints}");
    assert!(prints.contains("rms: -6.0206")&&prints.contains("peak: -6.0206"),"{prints}");
}

#[test]
fn voices_allocate_and_release_notes_with_retrigger_options(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r notes;#X obj 20 70 else/voices -retrig 1 2 1;#X obj 20 130 print voice;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    for (note,velocity) in [(60,100),(64,90),(60,0)] {engine.message("notes","list",&[note.into(),velocity.into()]).unwrap();}
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
    assert!(prints.contains("voice: 0 60 100")&&prints.contains("voice: 1 64 90")&&prints.contains("voice: 0 60 0"),"{prints}");
}

#[test]
fn synth_helpers_create_and_render_without_pd_errors(){
    for class in ["bl.vsaw~ 220", "envgen~", "mono~", "gatenorm~", "randpulse2~ 1.5", "timed.gate~ 6", "lag~", "smooth~", "asr~", "adsr.m~", "plate.rev~ 50 0.75 0.5 0.5 0.5", "phaser~"] {
        let input=if class=="mono~" {"r notes"}else{"sig~ 1"};
        let source=format!("#N canvas 0 0 600 400 12;#X obj 20 20 {input};#X obj 20 70 else/{class};#X obj 20 200 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
        let mut engine=load(&source);let power=energy(&mut engine,160);
        assert!(power.is_finite(),"{class}");
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{class}: {prints}");
    }
}

#[test]
fn sustain_holds_note_off_until_pedal_release(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r notes;#X obj 20 70 else/suspedal -retrig 1;#X obj 20 130 pack f f;#X obj 20 170 print sustained;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 1;#X connect 2 0 3 0;");
    engine.message("notes","sustain",&[1.into()]).unwrap();
    engine.message("notes","list",&[60.into(),100.into()]).unwrap();
    engine.message("notes","list",&[60.into(),0.into()]).unwrap();
    let held=engine.take_prints();assert!(held.contains("sustained: 60 100")&&!held.contains("sustained: 60 0"),"{held}");
    engine.message("notes","sustain",&[0.into()]).unwrap();
    assert!(engine.take_prints().contains("sustained: 60 0"));
}

#[test]
fn canvas_setname_accepts_live_name_depth_and_mode_messages(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r naming;#X obj 20 70 else/canvas.setname old-canvas;#X connect 0 0 1 0;");
    engine.message("old-canvas","dirty",&[0.into()]).unwrap();
    engine.message("naming","name",&["new-canvas".into()]).unwrap();
    assert!(engine.message("old-canvas","dirty",&[0.into()]).is_err());
    engine.message("new-canvas","dirty",&[0.into()]).unwrap();
    engine.message("naming","depth",&[1.into()]).unwrap();
    engine.message("naming","mode",&[1.into()]).unwrap();
    engine.message("new-canvas","dirty",&[0.into()]).unwrap();
    let prints=engine.take_prints();assert!(!prints.contains("error:")&&!prints.contains("connection failed"),"{prints}");
}

#[test]
fn crush_module_loads_its_original_canvas_naming_connections(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 osc~ 220;#X obj 20 70 else/crush.m~;#X obj 20 240 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    assert!(energy(&mut engine,160)>0.01);
    let prints=engine.take_prints();assert!(!prints.contains("error:")&&!prints.contains("connection failed"),"{prints}");
}

#[test]
fn fader_curves_and_drive_process_multichannel_audio(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.25 0.75;#X obj 20 70 else/fader~ lin;#X obj 20 110 dac~ 1 2;#X obj 200 20 r curve;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 3 0 1 0;");
    let frame=engine.render_block()[32];assert!((frame[0]-0.25).abs()<0.001&&(frame[1]-0.75).abs()<0.001,"{frame:?}");
    engine.message("curve","quartic",&[]).unwrap();let frame=engine.render_block()[32];assert!((frame[0]-0.25f32.powi(4)).abs()<0.001&&(frame[1]-0.75f32.powi(4)).abs()<0.001,"{frame:?}");
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 sig~ 0.25 -0.75;#X obj 20 70 else/drive~ 2;#X obj 20 110 dac~ 1 2;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    let frame=engine.render_block()[32];assert!((frame[0]-0.5f32.tanh()).abs()<0.001&&(frame[1]-(-1.5f32).tanh()).abs()<0.001,"{frame:?}");
}

#[test]
fn trigger_hold_latches_a_pulse_and_clear_resets_it(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r pulse;#X obj 20 60 vline~;#X obj 20 100 else/trighold~;#X obj 20 150 dac~;#X obj 200 20 r control;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 4 0 2 0;");
    engine.message("pulse","float",&[0.7.into()]).unwrap();engine.render_block();engine.message("pulse","float",&[0.into()]).unwrap();
    for _ in 0..5 {assert!((engine.render_block()[32][0]-0.7).abs()<0.001);}
    engine.message("control","clear",&[]).unwrap();assert_eq!(engine.render_block()[32][0],0.);
}

#[test]
fn tabgen_writes_a_hanning_window_into_the_named_array(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 array define window 65;#X obj 20 60 r table-control;#X obj 20 100 else/tabgen window;#X obj 200 20 r index;#X obj 200 60 sig~ 32;#X obj 200 100 tabread~ window;#X obj 200 150 dac~;#X connect 1 0 2 0;#X connect 3 0 4 0;#X connect 4 0 5 0;#X connect 5 0 6 0;");
    engine.message("table-control","hanning",&[]).unwrap();assert!(engine.render_block()[32][0]>0.99);
    engine.message("index","float",&[0.into()]).unwrap();assert!(engine.render_block()[32][0].abs()<0.001);
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn four_and_eight_channel_meters_expose_live_vu_widgets(){
    for count in [4,8] {
        let mut source=format!("#N canvas 0 0 700 500 12;#X obj 20 20 sig~ 0.25;#X obj 20 70 else/meter{count}~;#X obj 20 260 dac~;#X connect 1 0 2 0;");
        for inlet in 0..count {source+=&format!("#X connect 0 0 1 {inlet};");}
        let mut engine=load(&source);energy(&mut engine,80);
        assert!((engine.render_block()[32][0]-0.25).abs()<0.001);
        let meters=views(&mut engine).iter().flat_map(|v|&v.controls).filter(|c|c.node.as_ref().and_then(|n|n.widget()).is_some_and(|w|w.name=="vu")).count();assert_eq!(meters,count);
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
    }
}

#[test]
fn nested_list_storage_supports_indexed_get_and_length(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 r store;#X obj 20 60 else/nlist data;#X obj 200 20 r query;#X obj 200 60 else/nlist.get data;#X obj 200 100 print element;#X obj 390 20 r length;#X obj 390 60 else/nlist.len data;#X obj 390 100 print length;#X connect 0 0 1 0;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 5 0 6 0;#X connect 6 0 7 0;");
    engine.message("store","list",&[10.into(),20.into(),"[".into(),30.into(),40.into(),"]".into()]).unwrap();
    engine.message("length","bang",&[]).unwrap();engine.message("query","list",&[2.into(),1.into()]).unwrap();
    let prints=engine.take_prints();assert!(prints.contains("length: 3")&&prints.contains("element: 40"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn midi_recorder_captures_and_dumps_note_bytes(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r midi-control;#X obj 20 70 else/midi;#X obj 20 140 print midi-byte;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    engine.message("midi-control","record",&[]).unwrap();
    for value in [144,60,100,128,60,0]{engine.message("midi-control","float",&[value.into()]).unwrap();}
    engine.message("midi-control","stop",&[]).unwrap();engine.message("midi-control","dump",&[]).unwrap();
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
    for value in [144,60,100,128,0]{assert!(prints.contains(&format!("midi-byte: {value}")),"{prints}");}
}

#[test]
fn metronome_starts_ticks_and_stops_on_control_messages(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r clock-control;#X obj 20 70 else/metronome 600;#X obj 20 140 print beat;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    engine.message("clock-control","float",&[1.into()]).unwrap();energy(&mut engine,1000);
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(prints.matches("beat:").count()>=5,"{prints}");
    engine.message("clock-control","float",&[0.into()]).unwrap();engine.take_prints();energy(&mut engine,300);assert!(!engine.take_prints().contains("beat:"));
}

#[test]
fn embedded_nested_lists_restore_in_each_pd_instance(){
    let source=|value|format!("#N canvas 0 0 500 300 12;#X obj 20 20 else/nlist data;#C list {value} [20 30];#C keep 1;#C restore;#X obj 200 20 r query;#X obj 200 60 else/nlist.get data;#X obj 200 110 print restored;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    let mut first=load(&source(10));let mut second=load(&source(99));
    for (engine,value) in [(&mut first,10),(&mut second,99)] {
        engine.message("query","float",&[0.into()]).unwrap();let prints=engine.take_prints();
        assert!(prints.contains(&format!("restored: {value}")),"{prints}");assert!(!prints.contains("error:")&&!prints.contains("garbage bindings"),"{prints}");
    }
}

#[test]
fn dictionary_storage_returns_json_values_by_key(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r json;#X obj 20 60 else/dict data;#X obj 200 20 r key;#X obj 200 60 else/dict.get data;#X obj 200 110 print value;#X connect 0 0 1 0;#X connect 2 0 3 0;#X connect 3 0 4 0;");
    engine.message("json","list",&["{\"freq\":440,\"gain\":0.5}".into()]).unwrap();
    engine.message("key","symbol",&["freq".into()]).unwrap();engine.message("key","symbol",&["gain".into()]).unwrap();
    let prints=engine.take_prints();assert!(prints.contains("value: 440")&&prints.contains("value: 0.5"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn sequencer_steps_through_values_and_wraps(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r step;#X obj 20 60 else/sequencer 10 20 30;#X obj 20 110 print sequence;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    for _ in 0..4 {engine.message("step","bang",&[]).unwrap();}
    let prints=engine.take_prints();for value in [10,20,30] {assert!(prints.contains(&format!("sequence: {value}")),"{prints}");}assert_eq!(prints.matches("sequence: 10").count(),2,"{prints}");assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn oscillator_bank_generates_audio_and_amplitude_updates_silence_it(){
    let mut engine=load("#N canvas 0 0 400 300 12;#X obj 20 20 r bank;#X obj 20 70 else/oscbank~ 220 -partial 1 2 -amp 1 0.5;#X obj 20 170 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    let audible=energy(&mut engine,300);let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(audible>1.,"{audible} {prints}");
    engine.message("bank","amp",&[0.into(),0.into()]).unwrap();energy(&mut engine,100);assert!(energy(&mut engine,50)<0.000001);
}

#[test]
fn allpass_filters_preserve_magnitude_change_phase_and_bypass(){
    for class in ["allpass.2nd~ 750 1", "allpass.2nd~ -bw 500 0.5", "allpass.2nd~ 1000 0.1", "allpass.2nd~", "allpass.filt~"] {
        let source=format!("#N canvas 0 0 500 300 12;#X obj 20 20 osc~ 440;#X obj 20 70 else/{class};#X obj 20 140 dac~;#X obj 240 20 r filter;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 0 0 2 1;#X connect 3 0 1 0;");
        let mut engine=load(&source);
        if class=="allpass.2nd~"||class=="allpass.filt~" {
            engine.message("filter","freq",&[750.into()]).unwrap();engine.message("filter","reson",&[1.into()]).unwrap();
        }
        energy(&mut engine,300);let mut power=[0f64;2];let mut difference=0.;
        for _ in 0..500 {for frame in engine.render_block(){assert!(frame.iter().all(|v|v.is_finite()));for i in 0..2 {power[i]+=(frame[i] as f64).powi(2);}difference+=(frame[0]-frame[1]).abs() as f64;}}
        assert!((power[0]/power[1]-1.).abs()<0.03,"{class}: {power:?}");assert!(difference>1.,"{class}: phase unchanged");
        engine.message("filter","bypass",&[1.into()]).unwrap();
        assert!(engine.render_block().iter().all(|frame|(frame[0]-frame[1]).abs()<0.00001),"{class}");
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{class}: {prints}");
    }
}

#[test]
fn multichannel_crossfade_selects_either_stereo_input(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ 0.25 0.5;#X obj 200 20 sig~ -0.5 -0.75;#X obj 20 90 else/xfade.mc~;#X obj 20 160 dac~ 1 2;#X obj 360 20 r mix;#X connect 0 0 2 0;#X connect 1 0 2 1;#X connect 2 0 3 0;#X connect 4 0 2 2;");
    for (position,expected) in [(-1, [0.25,0.5]),(1,[-0.5,-0.75])] {
        engine.message("mix","float",&[position.into()]).unwrap();let frame=engine.render_block()[32];
        assert!((frame[0]-expected[0]).abs()<0.00001&&(frame[1]-expected[1]).abs()<0.00001,"{frame:?}");
    }
    let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}


#[test]
fn canvas_query_depth_gop_and_dynamic_window_receiver(){
    let source="#N canvas 0 0 600 400 12;#X obj 10 10 r query;#X obj 10 40 else/canvas.name;#X obj 10 70 print root-name;#N canvas 0 0 300 200 child 0;#X obj 10 10 r query;#X obj 10 40 else/canvas.name;#X obj 10 70 print child-name;#X obj 150 40 else/canvas.name 1;#X obj 150 70 print parent-name;#X obj 10 110 else/canvas.pos;#X obj 10 140 print child-pos;#X obj 150 110 else/canvas.gop;#X obj 150 140 print gop;#X obj 230 10 r depth;#X coords 0 1 10 -1 180 90 1 10 20;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 0 0 3 0;#X connect 3 0 4 0;#X connect 0 0 5 0;#X connect 5 0 6 0;#X connect 0 0 7 0;#X connect 7 0 8 0;#X connect 9 0 1 0;#X restore 20 30 pd child;#X connect 0 0 1 0;#X connect 1 0 2 0;";
    let mut engine=load(source);engine.take_prints();engine.message("query","bang",&[]).unwrap();let prints=engine.take_prints();
    let name=|tag:&str|prints.lines().find_map(|line|line.strip_prefix(tag)).unwrap().trim().strip_prefix("symbol ").unwrap().to_owned();
    assert_eq!(name("root-name: "),name("parent-name: "));assert_ne!(name("root-name: "),name("child-name: "));
    assert!(prints.contains("child-pos: 20 30"),"{prints}");assert!(prints.contains("gop: 1 180 90 10 20 190 110"),"{prints}");
    // canvas.name symbols are real receiver aliases, not display-only strings.
    engine.message(&name("child-name: "),"coords",&[0.into(),1.into(),10.into(),(-1).into(),200.into(),100.into(),1.into(),10.into(),20.into()]).unwrap();
    engine.message("depth","float",&[1.into()]).unwrap();engine.message("query","bang",&[]).unwrap();let prints=engine.take_prints();assert!(prints.contains(&format!("child-name: symbol {}",name("root-name: "))),"{prints}");assert!(prints.contains("gop: 1 200 100"),"{prints}");
}
#[test]
fn canvas_state_observers_follow_real_host_events_without_repeated_output(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 10 10 else/canvas.bounds;#X obj 10 40 print bounds;#X obj 10 70 else/canvas.vis;#X obj 10 100 print visible;#X obj 200 10 else/canvas.active;#X obj 200 40 print active;#X obj 200 70 else/canvas.active -name;#X obj 200 100 print focused;#X obj 400 10 else/canvas.edit;#X obj 400 40 print edit;#X connect 0 0 1 0;#X connect 2 0 3 0;#X connect 4 0 5 0;#X connect 6 0 7 0;#X connect 8 0 9 0;");engine.take_prints();
    engine.editor_canvas_state(0,true,true,false,[10.,20.,300.,200.]);let prints=engine.take_prints();for text in ["bounds: 10 20 310 220","visible: 1","active: 1","focused: symbol .x"]{assert!(prints.contains(text),"{prints}");}
    engine.editor_canvas_state(0,true,true,false,[10.,20.,300.,200.]);assert!(engine.take_prints().is_empty());
    engine.editor_canvas_state(0,false,true,true,[10.,20.,400.,250.]);let prints=engine.take_prints();assert!(prints.contains("active: 0"),"{prints}");assert!(prints.contains("edit: 1"),"{prints}");assert!(prints.contains("bounds: 10 20 410 270"),"{prints}");
    engine.editor_canvas_state(0,false,false,true,[10.,20.,400.,250.]);assert!(engine.take_prints().contains("visible: 0"));
}
#[test]
fn canvas_mouse_reports_offsets_edit_mode_and_global_wheel(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 10 10 r mouse-control;#X obj 10 40 else/canvas.mouse;#X obj 10 90 print click;#X obj 100 90 print x;#X obj 200 90 print y;#X obj 300 40 else/canvas.mouse 0 0 1;#X obj 300 90 print edit-click;#X obj 10 150 else/mouse;#X obj 10 210 print global-click;#X obj 110 210 print global-x;#X obj 210 210 print global-y;#X obj 310 210 print wheel-y;#X obj 410 210 print wheel-x;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;#X connect 1 2 4 0;#X connect 5 0 6 0;#X connect 7 0 8 0;#X connect 7 1 9 0;#X connect 7 2 10 0;#X connect 7 3 11 0;#X connect 7 4 12 0;");engine.editor_canvas_state(0,true,true,false,[0.,0.,600.,400.]);engine.take_prints();
    engine.editor_canvas_mouse(0,0,[12.,34.],[112.,234.],[0.,0.]);let prints=engine.take_prints();for text in ["click: 1","x: 12","y: 34","global-x: 112","global-y: 234"]{assert!(prints.contains(text),"{prints}");}
    engine.message("mouse-control","zero",&[]).unwrap();engine.editor_canvas_mouse(0,1,[20.,40.],[120.,240.],[0.,0.]);let prints=engine.take_prints();assert!(prints.contains("x: 8"),"{prints}");assert!(prints.contains("y: 6"),"{prints}");
    engine.message("mouse-control","reset",&[]).unwrap();engine.editor_canvas_mouse(0,2,[20.,40.],[120.,240.],[0.,0.]);assert!(engine.take_prints().contains("click: 0"));
    engine.editor_canvas_state(0,true,true,true,[0.,0.,600.,400.]);engine.take_prints();engine.editor_canvas_mouse(0,0,[20.,40.],[120.,240.],[0.,0.]);let prints=engine.take_prints();assert!(!prints.lines().any(|line|line.starts_with("click: ")),"{prints}");assert!(prints.contains("edit-click: 1"),"{prints}");
    engine.editor_canvas_mouse(0,3,[0.,0.],[0.,0.],[2.,-3.]);let prints=engine.take_prints();assert!(prints.contains("wheel-x: 2"),"{prints}");assert!(prints.contains("wheel-y: -3"),"{prints}");
}
#[test]
fn canvas_observers_are_isolated_between_engine_instances_and_clean_up(){
    let source="#N canvas 0 0 300 200 12;#X obj 10 10 else/canvas.active;#X obj 10 40 print active;#X obj 150 10 else/canvas.name;#X obj 150 40 print name;#X connect 0 0 1 0;#X connect 2 0 3 0;";
    let mut first=load(source);let mut second=load(source);first.take_prints();second.take_prints();first.editor_focus(0,true);assert!(first.take_prints().contains("active: 1"));assert!(second.take_prints().is_empty());
    drop(first);for _ in 0..10{let mut temporary=load(source);temporary.editor_canvas_state(0,true,true,false,[0.,0.,300.,200.]);assert!(!temporary.take_prints().contains("error:"));}
    second.editor_canvas_state(0,true,true,false,[0.,0.,300.,200.]);assert!(second.take_prints().contains("active: 1"));
}

#[test]
fn upstream_rounding_controls_handle_negative_lists(){
    for (name,expected) in [("ceil","rounded: -1 2 0"),("floor","rounded: -2 1 0"),("trunc","rounded: -1 1 0")]{
        let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r values;#X obj 20 60 else/{name};#X obj 20 100 print rounded;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        engine.message("values","list",&[(-1.25).into(),1.75.into(),0.into()]).unwrap();
        let prints=engine.take_prints();assert!(prints.contains(expected),"{name}: {prints}");assert!(!prints.contains("error:"),"{prints}");
    }
}
#[test]
fn upstream_signal_rounding_and_folding_produce_expected_audio(){
    for (name,input,expected) in [("floor~",-1.25,-2.),("ceil~",-1.25,-1.),("trunc~",-1.25,-1.),("fold~ 0 1",1.25,0.75)]{
        let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ {input};#X obj 20 60 else/{name};#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        engine.render_block();assert!(engine.render_block().iter().all(|frame|(frame[0]-expected).abs()<0.0001),"{name}");
        assert!(!engine.take_prints().contains("error:"));
    }
}
#[test]
fn upstream_slew_limits_rising_and_falling_audio(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r level;#X obj 20 60 sig~;#X obj 20 100 else/slew2~ 480 960;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    engine.render_block();engine.message("level","float",&[1.into()]).unwrap();
    let rising=engine.render_block().to_vec();assert!(rising.windows(2).all(|w|((w[1][0]-w[0][0])-0.01).abs()<0.0001),"{rising:?}");
    for _ in 0..4{engine.render_block();}engine.message("level","float",&[0.into()]).unwrap();
    let falling=engine.render_block().to_vec();assert!(falling[0][0]>0.95&&falling[49][0].abs()<0.0001,"{falling:?}");
    assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn upstream_gate_delay_waits_then_resets_when_gate_closes(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r gate;#X obj 20 60 sig~;#X obj 20 100 else/gatedelay~ 1;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    engine.render_block();engine.message("gate","float",&[1.into()]).unwrap();
    let block=engine.render_block().to_vec();assert!(block[..48].iter().all(|f|f[0]==0.),"{block:?}");assert!(block[48..].iter().all(|f|f[0]==1.),"{block:?}");
    engine.message("gate","float",&[0.into()]).unwrap();assert!(engine.render_block().iter().all(|f|f[0]==0.));
    assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn crossfade_gate_routes_and_closes_real_audio(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ 0.5;#X obj 20 60 else/xgate~ 2 0 1;#X obj 240 20 r route;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 2 0 1 0;#X connect 1 0 3 0;#X connect 1 1 3 1;");
 for (route,expected) in [(1,[0.5,0.]),(2,[0.,0.5]),(0,[0.,0.])]{
  engine.message("route","float",&[route.into()]).unwrap();for _ in 0..4{engine.render_block();}
  assert!(engine.render_block().iter().all(|f|(f[0]-expected[0]).abs()<0.0001&&(f[1]-expected[1]).abs()<0.0001));
 }
 assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn table_reader_uses_saved_array_data(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 array define -k sample 4;#A 0 0.25 0.25 0.25 0.25;#X obj 20 60 sig~ 0.5;#X obj 20 100 else/tabreader~ sample;#X obj 20 140 dac~;#X connect 1 0 2 0;#X connect 2 0 3 0;");
 engine.render_block();assert!(engine.render_block().iter().all(|f|(f[0]-0.25).abs()<0.0001));assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn seeded_noise_repeats_and_stays_finite(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r seed;#X obj 20 60 else/pink~;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
 engine.message("seed","seed",&[123.into()]).unwrap();let first=engine.render_block().to_vec();
 engine.message("seed","seed",&[123.into()]).unwrap();let second=engine.render_block().to_vec();
 assert_eq!(first,second);assert!(first.iter().any(|f|f[0].abs()>0.00001));assert!(first.iter().all(|f|f[0].is_finite()&&f[0].abs()<2.));assert!(!engine.take_prints().contains("error:"));
}

#[test]
fn named_else_delay_passes_audio_after_its_delay(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ 0.25;#X obj 20 60 else/del.in~ usage-delay 100;#X obj 20 100 else/del.out~ usage-delay 5;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 2 0 3 0;");
 for _ in 0..20{engine.render_block();}assert!(engine.render_block().iter().all(|f|(f[0]-0.25).abs()<0.0001));let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn arpeggiator_and_arp_emit_held_notes_and_release_them(){
 for name in ["arpeggiator","arp"]{
 let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r notes;#X obj 20 60 else/{name} -ext -on 120 0.75;#X obj 20 100 print arp-note;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
 for pitch in [67,60,64]{engine.message("notes","list",&[pitch.into(),100.into()]).unwrap();}
 for _ in 0..3{engine.message("notes","bang",&[]).unwrap();for _ in 0..100{engine.render_block();}}
 let prints=engine.take_prints();assert!(!prints.contains("error:"),"{name}: {prints}");
 for pitch in [60,64,67]{assert!(prints.contains(&format!("arp-note: {pitch} 100")),"{name}: {prints}");assert!(prints.contains(&format!("arp-note: {pitch} 0")),"{name}: {prints}");}
 engine.message("notes","float",&[0.into()]).unwrap();engine.take_prints();for _ in 0..3{engine.message("notes","bang",&[]).unwrap();}let stopped=engine.take_prints();assert!(!stopped.contains("100"),"{stopped}");
 }
}
#[test]
fn histogram_dollar_zero_name_is_visible_to_external_array_objects(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r input;#X obj 20 60 else/histogram \\$0-hist;#X obj 200 20 r read;#X obj 200 60 array sum \\$0-hist;#X obj 200 100 print total;#X connect 0 0 1 0;#X connect 2 0 3 0;#X connect 3 0 4 0;");
    engine.message("input","float",&[60.into()]).unwrap();
    engine.message("input","float",&[60.into()]).unwrap();
    engine.message("read","bang",&[]).unwrap();
    let logs=engine.take_prints();assert!(logs.contains("total: 2"),"{logs}");assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
}

#[test]
fn arpeggiator_internal_clock_and_random_mode_use_only_held_notes(){
 for (flags,external) in [("-on",false),("-random -ext -on",true)]{
 let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r notes;#X obj 20 60 else/arpeggiator {flags} 120 0.75;#X obj 20 100 print note;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
 for pitch in [60,64,67]{engine.message("notes","list",&[pitch.into(),90.into()]).unwrap();}
 for _ in 0..12{if external{engine.message("notes","bang",&[]).unwrap();}for _ in 0..100{engine.render_block();}}
 let prints=engine.take_prints();assert!(!prints.contains("error:"),"{flags}: {prints}");
 let notes=prints.lines().filter(|l|l.starts_with("note: ")&&l.ends_with(" 90")).collect::<Vec<_>>();assert!(notes.len()>=6,"{flags}: {prints}");assert!(notes.iter().all(|l|["note: 60 90","note: 64 90","note: 67 90"].contains(l)),"{prints}");
 for pitch in [60,64,67]{engine.message("notes","list",&[pitch.into(),0.into()]).unwrap();}for _ in 0..200{engine.render_block();}engine.take_prints();for _ in 0..4{if external{engine.message("notes","bang",&[]).unwrap();}for _ in 0..100{engine.render_block();}}assert!(!engine.take_prints().contains(" 90"));
 }
}

#[test]
fn upstream_arpeggiator_audio_subpatch_produces_sound(){
 let source=std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"),"/tests/fixtures/else/arpeggiator-help.pd")).unwrap();let mut engine=load(&source);engine.editor_output_level(0.55);
 let patch={let mut p=Patch::parse(&source).unwrap();p.ensure_ids(&mut 1);p};let index=patch.nodes.iter().position(|n|n.text=="pd example").unwrap();let child=&patch.children[&index];let id=child.ids[0];
 engine.message(&format!("__gpui_in_{id}"),"on",&[60.into()]).unwrap();let e=energy(&mut engine,300);assert!(e>0.001,"{e}: {}",engine.take_prints());
}

#[test]
fn args_help_companion_resolves_namespace_and_reports_creation_arguments(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r query;#X obj 20 60 else/args-example 1 2 3;#X obj 20 100 print args-result;#X connect 0 0 1 0;#X connect 1 0 2 0;");
 engine.message("query","bang",&[]).unwrap();let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(prints.contains("args-result: 1 2 3"),"{prints}");
}

#[test]
fn else_avg_averages_inputs_counts_and_clears(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r input;#X obj 20 60 else/avg 4;#X obj 20 100 print average;#X obj 200 100 print count;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;");
 for v in [2,4,6,8]{engine.message("input","float",&[v.into()]).unwrap();}let prints=engine.take_prints();assert!(prints.contains("average: 5")&&prints.contains("count: 4"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
 engine.message("input","clear",&[]).unwrap();engine.message("input","float",&[10.into()]).unwrap();let prints=engine.take_prints();assert!(prints.contains("average: 10")&&prints.contains("count: 1"),"{prints}");
}

#[test]
fn harmonic_lists_support_bang_fractional_indices_and_subharmonics(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r input;#X obj 20 60 else/list.harm 100 4;#X obj 20 100 print harmonics;#X connect 0 0 1 0;#X connect 1 0 2 0;");
 engine.message("input","bang",&[]).unwrap();let prints=engine.take_prints();assert!(prints.contains("harmonics: 100 200 300 400"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
 engine.message("input","list",&[200.into(),3.into(),0.5.into()]).unwrap();assert!(engine.take_prints().contains("harmonics: 200 300 400"));
 engine.message("input","sub",&[1.into()]).unwrap();engine.message("input","bang",&[]).unwrap();let prints=engine.take_prints();let values=prints.lines().find_map(|l|l.strip_prefix("harmonics: ")).unwrap().split_whitespace().map(|s|s.parse::<f32>().unwrap()).collect::<Vec<_>>();assert_eq!(values.len(),3);for (got,want) in values.iter().zip([200.,200./1.5,100.]){assert!((got-want).abs()<0.001,"{values:?}");}
}

#[test]
fn chrono_timer_and_bare_alias_count_down_and_finish(){
 for name in ["else/chrono","chrono"]{
 let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r input;#X obj 20 60 {name} -t 0 1;#X obj 20 100 print time;#X obj 200 100 print finished;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;"));
 engine.message("input","float",&[1.into()]).unwrap();energy(&mut engine,900);let prints=engine.take_prints();assert!(!prints.contains("error:"),"{name}: {prints}");assert!(prints.contains("00:00")&&prints.contains("finished: bang"),"{name}: {prints}");
 }
}

#[test]
fn multichannel_pan_gain_controls_the_audio(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ 0.25;#X obj 20 60 else/pan~ 2;#X obj 240 20 r control;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 2 0 1 0;#X connect 1 0 3 0;#X connect 1 1 3 1;");
 assert!(energy(&mut engine,100)>0.01);engine.message("control","gain",&[0.into()]).unwrap();energy(&mut engine,10);assert!(energy(&mut engine,20)<0.00001);let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}
#[test]
fn bandstop_rejects_center_frequency_and_bypass_restores_it(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 osc~ 1000;#X obj 20 60 else/bandstop~ 1000 1;#X obj 240 20 r control;#X obj 20 140 dac~;#X connect 0 0 1 0;#X connect 2 0 1 0;#X connect 1 0 3 0;");
 energy(&mut engine,400);let filtered=energy(&mut engine,100);engine.message("control","bypass",&[1.into()]).unwrap();let bypass=energy(&mut engine,100);assert!(bypass>10.&&filtered<bypass*0.01,"{filtered}/{bypass}");assert!(!engine.take_prints().contains("error:"));
}
#[test]
fn gate_clone_helpers_resolve_and_pass_audio(){
 for name in ["gatemin~","gaterelease~"]{
 let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ 1;#X obj 20 60 else/{name} 10;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;"));assert!(energy(&mut engine,100)>0.01);let prints=engine.take_prints();assert!(!prints.contains("error:"),"{name}: {prints}");
 }
}

#[test]
fn filter_banks_resolve_clones_and_amplitude_controls_mute_audio(){
 for name in ["bpbank~","resonbank2~"]{
 let mut engine=if name=="bpbank~"{load("#N canvas 0 0 600 400 12;#X obj 20 20 noise~;#X obj 20 60 else/bpbank~ -freq 200 500 -amp 1 1;#X obj 260 20 r bank;#X obj 20 150 dac~;#X connect 0 0 1 0;#X connect 2 0 1 0;#X connect 1 0 3 0;")}else{load("#N canvas 0 0 600 400 12;#X obj 20 20 r hit;#X msg 20 50 1 0 \\, 0 0 0.1;#X obj 20 80 vline~;#X obj 20 120 else/resonbank2~ -freq 1 -time 1 -partial 200 500 -decay 100 100 -amp 1 1;#X obj 20 180 dac~;#X obj 260 20 r bank;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 1;#X connect 3 0 4 0;#X connect 5 0 3 0;")};
 if name=="resonbank2~"{energy(&mut engine,30);engine.message("hit","bang",&[]).unwrap();}
 assert!(energy(&mut engine,200)>0.001,"{name}: {}",engine.take_prints());engine.message("bank","amp",&[0.into(),0.into()]).unwrap();energy(&mut engine,200);assert!(energy(&mut engine,30)<0.00001,"{name}");let prints=engine.take_prints();assert!(!prints.contains("error:"),"{name}: {prints}");
 }
}

#[test]
fn note_out_emits_midi_note_bytes_in_external_mode(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r note;#X obj 20 60 else/note.out -ext;#X obj 20 100 print midi-byte;#X connect 0 0 1 0;#X connect 1 0 2 0;");engine.message("note","list",&[60.into(),100.into()]).unwrap();let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(prints.contains("midi-byte: 144")&&prints.contains("midi-byte: 60")&&prints.contains("midi-byte: 100"),"{prints}");
}

#[test]
fn second_order_filter_bank_and_blip_produce_audio_without_missing_dependencies(){
 for source in ["#N canvas 0 0 500 300 12;#X obj 20 20 noise~;#X obj 20 60 else/bp2bank~ -freq 200 500 -amp 1 1;#X obj 20 100 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;", "#N canvas 0 0 500 300 12;#X obj 20 20 else/blip~ 220 8;#X obj 20 100 dac~;#X connect 0 0 1 0;"]{
 let mut engine=load(source);assert!(energy(&mut engine,200)>0.001);let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
 }
}

#[test]
fn angle_conversions_and_aftertouch_bytes_match_their_inputs(){
 for (name,input,expected) in [("rad2deg",std::f64::consts::PI/2.,90.),("deg2rad",180.,std::f64::consts::PI)]{
 let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r input;#X obj 20 60 else/{name};#X obj 20 100 print angle;#X connect 0 0 1 0;#X connect 1 0 2 0;"));engine.message("input","float",&[input.into()]).unwrap();let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");let value=prints.lines().find_map(|l|l.strip_prefix("angle: ")).unwrap().parse::<f64>().unwrap();assert!((value-expected).abs()<0.001,"{prints}");
 }
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r pressure;#X obj 20 60 else/touch.out -ext 2;#X obj 20 100 print byte;#X connect 0 0 1 0;#X connect 1 0 2 0;");engine.message("pressure","float",&[40.into()]).unwrap();let prints=engine.take_prints();assert!(prints.contains("byte: 209")&&prints.contains("byte: 40"),"{prints}");assert!(!prints.contains("error:"),"{prints}");
}

#[test]
fn tempo_unit_conversions_match_quarter_note_timing(){
 for (name,input,expected) in [("bpm2hz 1/4",120.,2.),("hz2bpm 1/4",2.,120.)]{
 let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r input;#X obj 20 60 else/{name};#X obj 20 100 print result;#X connect 0 0 1 0;#X connect 1 0 2 0;"));engine.message("input","float",&[input.into()]).unwrap();let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");let value=prints.lines().find_map(|l|l.strip_prefix("result: ")).unwrap().parse::<f64>().unwrap();assert!((value-expected).abs()<0.001,"{name}: {prints}");
 }
}
#[test]
fn pattern_emits_timed_events_and_stop_cancels_them(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 r transport;#X obj 20 60 else/pattern -tempo 120 1/4 1/4;#X obj 20 100 print pulse;#X connect 0 0 1 0;#X connect 1 0 2 0;");engine.message("transport","bang",&[]).unwrap();energy(&mut engine,1200);let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(prints.matches("pulse: bang").count()>=2,"{prints}");engine.message("transport","stop",&[]).unwrap();engine.take_prints();energy(&mut engine,1000);assert!(!engine.take_prints().contains("pulse:"));
}
#[test]
fn score2_reads_upstream_companion_and_stops_scheduled_notes(){
 let directory=std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"),"/tests/fixtures/else"));let mut engine=Engine::new(48000).unwrap();engine.search_path(directory).unwrap();let mut patch=Patch::parse("#N canvas 0 0 500 300 12;#X obj 20 20 r transport;#X obj 20 60 else/score2 score2-1.txt;#X obj 20 100 print score-note;#X connect 0 0 1 0;#X connect 1 0 2 0;").unwrap();patch.ensure_ids(&mut 1);engine.editor_load(LiveDocument::new(&patch,false,true),directory).unwrap();engine.message("transport","start",&[]).unwrap();energy(&mut engine,1200);let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");assert!(prints.contains("score-note: 70"),"{prints}");engine.message("transport","stop",&[]).unwrap();engine.take_prints();energy(&mut engine,1200);assert!(!engine.take_prints().contains("score-note:"));
}
#[test]
fn wavetable_reads_saved_array_samples(){
 let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 array define -k wavetable-data 8;#A 0 0.25 0.25 0.25 0.25 0.25 0.25 0.25 0.25;#X obj 20 60 else/wavetable~ wavetable-data 220;#X obj 20 100 dac~;#X connect 1 0 2 0;");engine.render_block();assert!(engine.render_block().iter().all(|f|(f[0]-0.25).abs()<0.0001));let prints=engine.take_prints();assert!(!prints.contains("error:"),"{prints}");
}
#[test]
fn histogram_records_queries_exports_and_creates_named_arrays(){
 for argument in ["-size 8","-size 8 histogram-test"] {
    let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r histogram-input;#X obj 20 60 else/histogram {argument};#X obj 20 110 print occurrence;#X obj 170 110 print export;#X obj 320 110 print query;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 3 0;#X connect 1 2 4 0;"));
    for _ in 0..2{engine.message("histogram-input","float",&[3.into()]).unwrap();}
    engine.message("histogram-input","list",&[3.into(),0.into()]).unwrap();
    engine.message("histogram-input","list",&[4.into(),100.into()]).unwrap();
    engine.message("histogram-input","query",&[3.into()]).unwrap();
    engine.message("histogram-input","export",&[]).unwrap();
    let logs=engine.take_prints();
    assert!(logs.contains("occurrence: 2 3")&&logs.contains("query: 2")&&logs.contains("export: 0 0 0 2 1 0 0 0"),"{argument}: {logs}");
    assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
    engine.message("histogram-input","clear",&[]).unwrap();
    engine.message("histogram-input","query",&[3.into()]).unwrap();
    assert!(engine.take_prints().contains("query: 0"));
    engine.message("histogram-input","size",&[4.into()]).unwrap();
    engine.message("histogram-input","export",&[]).unwrap();
    let logs=engine.take_prints();assert!(logs.contains("export: 0 0 0 0"),"{logs}");
    engine.message("histogram-input","import",&[1.into(),2.into(),3.into(),4.into()]).unwrap();
    engine.message("histogram-input","export",&[]).unwrap();
    let logs=engine.take_prints();assert!(logs.contains("export: 1 2 3 4"),"{logs}");assert!(!logs.contains("error:"),"{logs}");
 }
}
#[test]
fn random_float_flags_seed_replay_and_list_lengths_match_help(){
    for (args,n,low,high) in [("-seed 123 -100 100",1,-100.,100.),("-n 3 -100 100",3,-100.,100.),("-seed 123 -n 3 0.8 -0.2",3,-0.2,0.8)]{
        let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r random-input;#X obj 20 60 else/rand.f {args};#X obj 20 100 print random-result;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        let mut previous=String::new();
        if args.contains("-seed"){
            for _ in 0..5{engine.message("random-input","bang",&[]).unwrap();}
            let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
            previous=logs.lines().filter_map(|s|s.strip_prefix("random-result: ")).collect::<Vec<_>>().join("\n");
        }
        for _ in 0..2{
            engine.message("random-input","seed",&[123.into()]).unwrap();
            for _ in 0..5{engine.message("random-input","bang",&[]).unwrap();}
            let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{args}: {logs}");
            let lines=logs.lines().filter_map(|s|s.strip_prefix("random-result: ")).collect::<Vec<_>>();assert_eq!(lines.len(),5,"{logs}");
            for line in &lines{let values=line.split_whitespace().map(|s|s.parse::<f32>().unwrap()).collect::<Vec<_>>();assert_eq!(values.len(),n);assert!(values.iter().all(|&v|v>=low&&v<=high),"{args}: {values:?}");}
            let sequence=lines.join("\n");if !previous.is_empty(){assert_eq!(sequence,previous);}previous=sequence;
        }
        engine.message("random-input","n",&[2.into()]).unwrap();
        engine.message("random-input","seed",&[]).unwrap();
        engine.message("random-input","bang",&[]).unwrap();
        let logs=engine.take_prints();assert!(!logs.contains("error:"),"{logs}");assert_eq!(logs.lines().find_map(|s|s.strip_prefix("random-result: ")).unwrap().split_whitespace().count(),2);
    }
}
#[test]
fn pluck_bangs_from_note_triggers_reexcite_and_clear_stops_audio(){
    for name in ["pluck~","else/pluck~"]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 r note;#X obj 20 60 t b f;#X obj 20 110 {name} 0 3000;#X obj 20 160 dac~;#X obj 200 20 r clear;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 0;#X connect 2 0 3 0;#X connect 4 0 2 0;"));
        assert!(energy(&mut engine,10)<0.000001);
        for hz in [220.,330.,440.]{
            engine.message("note","float",&[hz.into()]).unwrap();assert!(energy(&mut engine,100)>0.01,"{name} {hz}");
            engine.message("clear","clear",&[]).unwrap();assert!(energy(&mut engine,10)<0.000001);
        }
        let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
    }
}
#[test]
fn random_control_family_emits_valid_lists_permutations_and_weighted_values(){
    for (object,input,n,low,high,integer) in [
        ("rand.i -seed 123 -n 3 -100 100","bang",3,-100.,100.,true),
        ("rand.dev -n 4 -int -50 100","float",4,950.,1100.,true),
        ("rand.list -seed 123 13 60 500 700","bang",1,13.,700.,true),
        ("rand.u -seed 123 4","bang",1,0.,3.,true),
        ("rand.hist -seed 123 -u 2 0 1","bang",1,0.,2.,true),
    ]{
        let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r random-input;#X obj 20 60 else/{object};#X obj 20 100 print result;#X connect 0 0 1 0;#X connect 1 0 2 0;"));
        let args=if input=="float"{vec![serde_json::json!(1000)]}else{vec![]};
        for _ in 0..12{engine.message("random-input",input,&args).unwrap();}
        let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{object}: {logs}");
        let rows=logs.lines().filter_map(|s|s.strip_prefix("result: ")).map(|line|line.split_whitespace().map(|s|s.parse::<f32>().unwrap()).collect::<Vec<_>>()).collect::<Vec<_>>();
        assert_eq!(rows.len(),12,"{object}: {logs}");
        for row in &rows{assert_eq!(row.len(),n,"{object}: {logs}");assert!(row.iter().all(|&v|v>=low&&v<=high&&(!integer||v.fract()==0.)),"{object}: {logs}");}
        if object.starts_with("rand.list"){assert!(rows.iter().all(|r|[13.,60.,500.,700.].contains(&r[0])));}
        if object.starts_with("rand.u"){for chunk in rows.chunks(4){let mut values=chunk.iter().map(|r|r[0]as i32).collect::<Vec<_>>();values.sort();assert_eq!(values,vec![0,1,2,3]);}}
        if object.starts_with("rand.hist"){for chunk in rows.chunks(3){let mut values=chunk.iter().map(|r|r[0]as i32).collect::<Vec<_>>();values.sort();assert_eq!(values,vec![0,0,2]);}}
    }
}
#[test]
fn random_distribution_uses_named_weights_and_pulse_controls_tick(){
    let mut engine=load("#N canvas 0 0 500 300 12;#X obj 20 20 array define -k weights 3;#A 0 0 0 1;#X obj 20 60 r random-input;#X obj 20 100 else/rand.dist weights 0 2;#X obj 20 140 print weighted;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    for _ in 0..10{engine.message("random-input","bang",&[]).unwrap();}
    let logs=engine.take_prints();assert_eq!(logs.matches("weighted: 2").count(),10,"{logs}");assert!(!logs.contains("error:"),"{logs}");
    for name in ["randpulse","randpulse2"]{
        let mut engine=load(&format!("#N canvas 0 0 400 300 12;#X obj 20 20 else/{name} -seed 123 20;#X obj 20 100 print pulse;#X connect 0 0 1 0;"));
        energy(&mut engine,1000);let logs=engine.take_prints();assert!(logs.contains("pulse:"),"{name}: {logs}");assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
    }
}
#[test]
fn random_audio_family_renders_independent_multichannel_voices(){
    for (object,trigger) in [("rand.f~ -seed 123 -ch 2 -0.5 0.5",true),("rand.i~ -seed 123 -ch 2 -4 4",true),("randpulse~ -seed 123 -ch 2 440 0.5",false),("randpulse2~ -seed 123 -ch 2 440",false)]{
        let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 else/impulse~ 1000;#X obj 20 70 else/{object};#X obj 20 110 snake~ out 2;#X obj 20 160 dac~;{}#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 2 1 3 1;",if trigger{"#X connect 0 0 1 0;"}else{""}));
        let(mut power,mut difference)=([0.;2],0.);
        for _ in 0..300{for frame in engine.render_block(){for ch in 0..2{assert!(frame[ch].is_finite());power[ch]+=frame[ch].powi(2);}difference+=(frame[0]-frame[1]).abs();}}
        assert!(power[0]>0.01&&power[1]>0.01&&difference>0.01,"{object}: {power:?}, {difference}");
        let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{object}: {logs}");
    }
}
#[test]
fn pluck_multichannel_broadcast_midi_lists_and_external_excitation_render(){
    for (args,freq,decay,noise) in [("","220 330","1500 3000",false),("-midi","57 64","-1500 3000",false),("-in -midi","57 64","3000",true)]{
        let mut engine=load(&format!("#N canvas 0 0 600 400 12;#X obj 20 20 sig~ {freq};#X obj 150 20 else/impulse~ 5;#X obj 280 20 sig~ {decay};#X obj 400 20 noise~;#X obj 20 90 else/pluck~ {args};#X obj 20 150 snake~ out 2;#X obj 20 200 dac~;#X connect 0 0 4 0;#X connect 1 0 4 1;#X connect 2 0 4 2;{}#X connect 4 0 5 0;#X connect 5 0 6 0;#X connect 5 1 6 1;",if noise{"#X connect 3 0 4 4;"}else{""}));
        let(mut power,mut difference)=([0.;2],0.);for _ in 0..400{for frame in engine.render_block(){for ch in 0..2{assert!(frame[ch].is_finite());power[ch]+=frame[ch].powi(2);}difference+=(frame[0]-frame[1]).abs();}}
        assert!(power[0]>0.01&&power[1]>0.01&&difference>0.01,"{args}: {power:?} {difference}");let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
    }
    for args in ["-midi 0 3000","-in -midi 0 3000"]{
        let mut engine=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r note;#X obj 20 60 else/pluck~ {args};#X obj 20 110 dac~;#X obj 200 20 noise~;#X connect 0 0 1 0;#X connect 1 0 2 0;{}",if args.starts_with("-in"){"#X connect 3 0 1 4;"}else{""}));
        engine.message("note","list",&[60.into(),100.into()]).unwrap();assert!(energy(&mut engine,100)>0.01,"{args}");
        engine.message("note","clear",&[]).unwrap();engine.message("note","list",&[60.into(),0.into()]).unwrap();assert!(energy(&mut engine,30)<0.000001);
        let logs=engine.take_prints();assert!(!logs.contains("error:"),"{logs}");
    }
    let mut forced=load("#N canvas 0 0 500 300 12;#X obj 20 20 sig~ 0;#X obj 120 20 r note;#X obj 20 70 else/pluck~ -midi 0 3000;#X obj 20 120 dac~;#X connect 0 0 2 0;#X connect 1 0 2 0;#X connect 2 0 3 0;");
    forced.message("note","list",&[60.into(),100.into()]).unwrap();assert!(energy(&mut forced,20)<0.000001);
    forced.message("note","midi_active",&[1.into()]).unwrap();forced.message("note","list",&[60.into(),100.into()]).unwrap();assert!(energy(&mut forced,100)>0.01);
}
#[test]
fn pluck_module_and_voices_abstractions_load_and_make_polyphonic_audio(){
    let mut engine=load("#N canvas 0 0 600 400 12;#X obj 20 20 r note;#X obj 20 70 else/voices~ 4;#X obj 20 120 else/pluck~ -midi 0 5000 15000;#X obj 20 170 else/sum~;#X obj 20 220 dac~;#X obj 300 20 else/pluck.m~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 1;#X connect 2 0 3 0;#X connect 3 0 4 0;");
    engine.message("note","list",&[60.into(),100.into()]).unwrap();assert!(energy(&mut engine,100)>0.01);
    engine.message("note","list",&[64.into(),90.into()]).unwrap();assert!(energy(&mut engine,100)>0.01);
    let logs=engine.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
    let mut module=load("#N canvas 0 0 500 400 12;#X obj 20 20 r note;#X obj 20 60 else/pluck.m~;#X obj 20 360 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;");
    energy(&mut module,100);
    module.message("note","voices",&[4.into()]).unwrap();energy(&mut module,100);
    module.message("note","list",&[60.into(),100.into()]).unwrap();
    let sound=energy(&mut module,200);let logs=module.take_prints();assert!(sound>0.01,"module silent: {sound}, {logs}");assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");
}
