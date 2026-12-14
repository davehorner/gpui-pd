#![cfg(all(feature="native",feature="ext-else",not(target_family="wasm")))]
use pd_runtime::{native::Engine,model::Patch,live::LiveDocument};
fn load(source:&str)->Engine{
    let mut e=Engine::new(48000).unwrap();let mut p=Patch::parse(source).unwrap();p.ensure_ids(&mut 1);
    e.editor_load(LiveDocument::new(&p,false,true),&std::env::temp_dir()).unwrap();e
}
fn clean(e:&mut Engine){let logs=e.take_prints();assert!(!logs.contains("error:")&&!logs.contains("couldn't create"),"{logs}");}
#[test]
fn graph_gop_with_invisible_latin1_array_name_is_valid_json_and_pd(){
    let mut e=load("#N canvas 0 0 500 300 12;#X obj 20 20 osc~ 220;#X obj 20 70 else/graph~;#X connect 0 0 1 0;");
    for _ in 0..100{e.render_block();}
    let raw=e.editor_gops().unwrap().unwrap();let views=pd_runtime::gop::View::parse(&raw).unwrap();
    assert!(views.iter().flat_map(|v|&v.controls).any(|c|c.flags&2!=0));clean(&mut e);
}
#[test]
fn circle_clips_to_unit_disc_and_switches_display_modes(){
    for name in ["circle","else/circle"]{
        let mut e=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 {name} 200 -1 1 -1 1 1 229 227 225 229 227 225 102 110 111 1 1 0 0 0 empty empty 1;#X obj 20 240 print circle-xy;#X connect 0 0 1 0;"));
        e.message("__gpui_in_1","_gpui_pointer",&[0.into(),200.into(),200.into()]).unwrap();
        let state=e.editor_arrays().into_iter().find(|(id,_)|id=="1").unwrap().1;
        assert_eq!(state.len(),9);assert!((state[0]-0.8535534).abs()<0.0001);assert!((state[1]-0.8535534).abs()<0.0001);
        e.message("__gpui_in_1","mode",&[2.into()]).unwrap();
        assert_eq!(e.editor_arrays().into_iter().find(|(id,_)|id=="1").unwrap().1[6],2.);
        e.message("__gpui_in_1","set",&[0.5.into(),(-0.5).into()]).unwrap();e.message("__gpui_in_1","bang",&[]).unwrap();
        assert!(e.take_prints().contains("circle-xy: 0.5 -0.5"));clean(&mut e);
    }
}
#[test]
fn multichannel_f2s_lists_feed_independent_polyphonic_signals(){
    for name in ["f2s~","else/f2s~","float2sig~","else/float2sig~"]{
        let mut e=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 r values;#X obj 20 60 {name} 0;#X obj 20 100 snake~ out 2;#X obj 20 150 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 2 0 3 0;#X connect 2 1 3 1;"));
        e.message("values","list",&[0.25.into(),(-0.5).into()]).unwrap();e.render_block();
        assert!(e.render_block().iter().all(|f|(f[0]-0.25).abs()<0.0001&&(f[1]+0.5).abs()<0.0001),"{name}");clean(&mut e);
    }
}
#[test]
fn slider2d_pointer_and_programmatic_feedback_follow_reversed_ranges(){
    for name in ["slider2d","else/slider2d"]{
        let mut e=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 {name} 166 166 0 1 1 0 1 211 211 211 0 0 0 1 1 0 0 0 empty empty;#X obj 20 220 print xy;#X connect 0 0 1 0;"));
        e.message("__gpui_in_1","_gpui_pointer",&[0.into(),83.into(),41.5.into()]).unwrap();
        assert!(e.take_prints().contains("xy: 0.5 0.75"));
        let a=e.editor_arrays();assert_eq!(a.iter().find(|(id,_)|id=="1").unwrap().1,[0.5,0.25,1.,1.,0xd3d3d3 as f32,0.]);
        e.message("__gpui_in_1","set",&[0.25.into(),0.5.into()]).unwrap();assert!(!e.take_prints().contains("xy:"));
        e.message("__gpui_in_1","bang",&[]).unwrap();assert!(e.take_prints().contains("xy: 0.25 0.5"));clean(&mut e);
        let mut replacement=Patch::parse("#N canvas 0 0 300 200 12;#X obj 20 20 osc~ 220;#X obj 20 80 dac~;#X connect 0 0 1 0;").unwrap();replacement.ensure_ids(&mut 1);
        e.editor_load(LiveDocument::new(&replacement,false,true),&std::env::temp_dir()).unwrap();e.render_block();clean(&mut e);
    }
}
#[test]
fn wt2d_rectangular_grid_scans_all_corners_and_center(){
    let data=(0..6).flat_map(|frame|std::iter::repeat_n((frame+1)as f32/10.,8)).map(|n|n.to_string()).collect::<Vec<_>>().join(" ");
    for name in ["wt2d~","else/wt2d~"]{
        let mut e=load(&format!("#N canvas 0 0 500 300 12;#X obj 20 20 array define -k waves 48;#A 0 {data};#X obj 20 60 {name} -n 3 2 waves 440;#X obj 20 100 dac~;#X obj 200 20 r x;#X obj 300 20 r y;#X obj 400 20 r config;#X connect 1 0 2 0;#X connect 3 0 1 3;#X connect 4 0 1 4;#X connect 5 0 1 0;"));
        e.message("config","n",&[3.into(),2.into()]).unwrap();
        for(x,y,want)in [(0.,0.,0.1),(1.,0.,0.3),(0.,1.,0.4),(1.,1.,0.6),(0.5,0.5,0.35)]{
            e.message("x","float",&[x.into()]).unwrap();e.message("y","float",&[y.into()]).unwrap();e.render_block();
            assert!(e.render_block().iter().all(|f|(f[0]-want).abs()<0.0001),"{name}: {x},{y} => {want}");
        }clean(&mut e);
    }
}
fn wav()->Vec<u8>{
    let mut v=Vec::new();v.extend(b"RIFF");v.extend((36+4096*4u32).to_le_bytes());v.extend(b"WAVEfmt ");v.extend(16u32.to_le_bytes());v.extend(1u16.to_le_bytes());v.extend(2u16.to_le_bytes());v.extend(48000u32.to_le_bytes());v.extend(192000u32.to_le_bytes());v.extend(4u16.to_le_bytes());v.extend(16u16.to_le_bytes());v.extend(b"data");v.extend((4096*4u32).to_le_bytes());for _ in 0..4096{v.extend(8192i16.to_le_bytes());v.extend((-16384i16).to_le_bytes());}v
}
#[test]
fn sfload_reads_stereo_wav_without_optional_media_decoder(){
    for name in ["sfload","else/sfload"]{
        let source=format!("#N canvas 0 0 500 300 12;#X obj 0 0 array define 0-buffer 1;#X obj 0 30 array define 1-buffer 1;#X obj 0 60 r load;#X obj 0 90 {name} buffer;#X obj 0 120 print metadata;#X obj 200 60 sig~ 20;#X obj 200 90 tabread~ 0-buffer;#X obj 200 120 tabread~ 1-buffer;#X obj 200 150 dac~;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 5 0 6 0;#X connect 5 0 7 0;#X connect 6 0 8 0;#X connect 7 0 8 1;");
        let mut e=Engine::new(48000).unwrap();let audio=wav();e.load_assets("main.pd",&[("main.pd",source.as_bytes()),("stereo.wav",&audio)]).unwrap();
        e.message("load","load",&["stereo.wav".into()]).unwrap();e.render_block();let f=e.render_block()[32];let logs=e.take_prints();assert!((f[0]-0.25).abs()<0.001&&(f[1]+0.5).abs()<0.001,"{f:?} {logs}");
        assert!(logs.contains("metadata: 4096 48000 2 32"),"{logs}");assert!(!logs.contains("error:"),"{logs}");
    }
}
