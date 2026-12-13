#![cfg(all(feature = "media-gstreamer", not(target_family = "wasm")))]
use pd_runtime::native::Engine;
fn wav(frames: u32) -> Vec<u8> {
    let bytes = frames * 4;
    let mut v = Vec::new();
    v.extend(b"RIFF");
    v.extend((36 + bytes).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend(48000u32.to_le_bytes());
    v.extend(192000u32.to_le_bytes());
    v.extend(4u16.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend(bytes.to_le_bytes());
    for _ in 0..frames {
        v.extend(8192i16.to_le_bytes());
        v.extend((-16384i16).to_le_bytes());
    }
    v
}
fn player(args: &str) -> Engine {
    player_with_audio(args, wav(4096))
}
fn player_with_audio(args: &str, audio: Vec<u8>) -> Engine {
    let mut engine = Engine::new(48000).unwrap();
    let source = format!(
        "#N canvas 0 0 500 400 12;#X obj 20 20 r control;#X obj 20 70 else/player~ {args};#X obj 20 150 dac~;#X obj 250 150 print done;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 1;#X connect 1 2 3 0;"
    );
    engine
        .load_assets(
            "parent.pd",
            &[("parent.pd", source.as_bytes()), ("stereo.wav", &audio)],
        )
        .unwrap();
    let prints = engine.take_prints();
    assert!(!prints.contains("error:"), "{prints}");
    engine
}
fn message(engine: &mut Engine, selector: &str, args: &[serde_json::Value]) {
    engine.message("control", selector, args).unwrap();
}
#[test]
fn player_decodes_stereo_through_gstreamer_and_obeys_transport() {
    let mut engine = player("stereo.wav");
    assert!(engine.render_block().iter().all(|f| *f == [0., 0.]));
    message(&mut engine, "bang", &[]);
    engine.render_block();
    let block = engine.render_block();
    assert!(
        (block[32][0] - 0.25).abs() < 0.001 && (block[32][1] + 0.5).abs() < 0.001,
        "{:?}",
        block[32]
    );
    message(&mut engine, "pause", &[]);
    engine.render_block();
    assert!(engine.render_block().iter().all(|f| *f == [0., 0.]));
    message(&mut engine, "resume", &[]);
    engine.render_block();
    assert!(engine.render_block()[32][0] > 0.2);
    message(&mut engine, "stop", &[]);
    engine.render_block();
    assert!(engine.render_block().iter().all(|f| *f == [0., 0.]));
    let prints = engine.take_prints();
    assert!(!prints.contains("error:"), "{prints}");
}
#[test]
fn player_loops_and_reports_completion_when_loop_is_disabled() {
    let mut engine = player("-loop stereo.wav 1");
    for _ in 0..100 {
        assert!(
            engine
                .render_block()
                .iter()
                .flatten()
                .all(|v| v.is_finite())
        );
    }
    assert!(engine.render_block()[32][0] > 0.2);
    message(&mut engine, "loop", &[0.into()]);
    message(&mut engine, "bang", &[]);
    engine.take_prints();
    for _ in 0..80 {
        engine.render_block();
    }
    assert!(engine.take_prints().contains("done: bang"));
    assert!(engine.render_block().iter().all(|f| *f == [0., 0.]));
}
#[test]
fn player_missing_file_reports_an_error_without_failing_the_engine() {
    let mut engine = player("2");
    message(&mut engine, "open", &["missing.wav".into()]);
    let prints = engine.take_prints();
    assert!(
        prints.contains("not found") || prints.contains("can't open"),
        "{prints}"
    );
    assert!(
        engine
            .render_block()
            .iter()
            .flatten()
            .all(|v| v.is_finite())
    );
}
#[test]
fn player_speed_range_and_reverse_are_applied_by_pd() {
    let mut engine = player("stereo.wav");
    message(&mut engine, "speed", &[200.into()]);
    message(&mut engine, "bang", &[]);
    engine.take_prints();
    for _ in 0..40 {
        engine.render_block();
    }
    assert!(engine.take_prints().contains("done: bang"));
    message(&mut engine, "speed", &[50.into()]);
    message(&mut engine, "bang", &[]);
    engine.take_prints();
    for _ in 0..40 {
        engine.render_block();
    }
    assert!(!engine.take_prints().contains("done: bang"));
    assert!(engine.render_block()[32][0] > 0.2);
    message(&mut engine, "speed", &[100.into()]);
    message(&mut engine, "range", &[0.25.into(), 0.75.into()]);
    message(&mut engine, "bang", &[]);
    engine.take_prints();
    for _ in 0..40 {
        engine.render_block();
    }
    assert!(engine.take_prints().contains("done: bang"));
    let mut ramp = wav(4096);
    for i in 0..4096 {
        let value = ((i as i32 - 2048) * 8) as i16;
        ramp[44 + i * 4..46 + i * 4].copy_from_slice(&value.to_le_bytes());
    }
    let mut engine = player_with_audio("-speed -100 stereo.wav", ramp);
    message(&mut engine, "bang", &[]);
    let first = engine.render_block()[32][0];
    let next = engine.render_block()[32][0];
    assert!(first > 0.4 && next < first, "{first}, {next}");
}
#[test]
fn player_fades_its_array_audio() {
    let mut engine = player("-fade 20 stereo.wav");
    message(&mut engine, "bang", &[]);
    assert!(engine.render_block()[32][0].abs() < 0.05);
    for _ in 0..20 {
        engine.render_block();
    }
    assert!(engine.render_block()[32][0] > 0.2);
}

#[test]
fn extended_players_produce_finite_audio() {
    for class in ["pvoc.player~", "gran.player~", "player.mc~"] {
        let mut audio=wav(48000);
        for i in 0..48000 {
            let t=i as f32/48000.0;
            let value=((std::f32::consts::TAU*(437.0*t+173.0*t*t)).sin()*16000.0) as i16;
            audio[44+i*4..46+i*4].copy_from_slice(&value.to_le_bytes());
            audio[46+i*4..48+i*4].copy_from_slice(&value.to_le_bytes());
        }
        let stereo=if class=="player.mc~" {""} else {"#X connect 1 1 2 1;"};
        let source=format!("#N canvas 0 0 500 400 12;#X obj 20 20 r control;#X obj 20 70 else/{class} -loop stereo.wav;#X obj 20 150 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;{stereo}");
        let mut engine=Engine::new(48000).unwrap();
        engine.load_assets("parent.pd",&[("parent.pd",source.as_bytes()),("stereo.wav",&audio)]).unwrap();
        engine.render_block();
        message(&mut engine,"open",&["stereo.wav".into()]);
        message(&mut engine,"speed",&[100.into()]);
        if class=="gran.player~" {message(&mut engine,"transp",&[0.into()]);}
        if class=="gran.player~" {message(&mut engine,"size",&[100.into()]);message(&mut engine,"range",&[0.into(),1.into()]);message(&mut engine,"reload",&[]);}
        message(&mut engine,"bang",&[]);
        let mut peak=0f32;
        for _ in 0..800 {
            for frame in engine.render_block() {for value in frame {assert!(value.is_finite(),"{class}");peak=peak.max(value.abs());}}
        }
        let prints=engine.take_prints();
        assert!(!prints.contains("error:"),"{class}: {prints}");
        assert!(peak>0.01,"{class}: silent ({peak}) {prints}");
    }
}

#[test]
fn sfload_populates_companion_arrays() {
    let mut engine=Engine::new(48000).unwrap();
    let source=b"#N canvas 0 0 500 400 12;#X obj 0 0 array define 0-buffer 1;#X obj 0 30 array define 1-buffer 1;#X obj 0 60 r control;#X obj 0 90 else/sfload buffer;#X obj 0 120 print metadata;#X obj 200 60 sig~ 20;#X obj 200 90 tabread~ 0-buffer;#X obj 200 120 tabread~ 1-buffer;#X obj 200 150 dac~;#X connect 2 0 3 0;#X connect 3 0 4 0;#X connect 5 0 6 0;#X connect 5 0 7 0;#X connect 6 0 8 0;#X connect 7 0 8 1;";
    let audio=wav(4096);
    engine.load_assets("parent.pd",&[("parent.pd",source.as_slice()),("stereo.wav",&audio)]).unwrap();
    message(&mut engine,"load",&["stereo.wav".into()]);
    engine.render_block();
    let frame=engine.render_block()[32];
    let prints=engine.take_prints();
    assert!(!prints.contains("error:"),"{prints}");
    assert!((frame[0]-0.25).abs()<0.001&&(frame[1]+0.5).abs()<0.001,"{frame:?} {prints}");
    assert!(prints.contains("metadata: 4096 48000 2 32"),"{prints}");
}

#[test]
fn readsf_decodes_bundled_mp3_and_flac_with_native_transport() {
    let plain=wav(4096);
    for (name,audio) in [
        ("bubul.mp3",include_bytes!("../../../patches/extensions/else/Documentation/Extra-files/audio/bubul.mp3").as_slice()),
        ("violin.flac",include_bytes!("../../../patches/extensions/else/Documentation/Extra-files/audio/violin.flac").as_slice()),
        ("plain.wav",plain.as_slice()),
    ] {
        let mut engine=Engine::new(48000).unwrap();
        let source=b"#N canvas 0 0 400 300 12;#X obj 20 20 r control;#X obj 20 70 readsf~ 2;#X obj 20 150 dac~;#X connect 0 0 1 0;#X connect 1 0 2 0;#X connect 1 1 2 1;";
        engine.load_assets("parent.pd",&[("parent.pd",source.as_slice()),(name,audio)]).unwrap();
        message(&mut engine,"open",&[name.into()]);message(&mut engine,"start",&[]);
        let mut peak=0f32;
        for _ in 0..1000 {for frame in engine.render_block(){for value in frame {assert!(value.is_finite());peak=peak.max(value.abs());}}}
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{name}: {prints}");assert!(peak>0.01,"{name}: {peak}");
        message(&mut engine,"stop",&[]);engine.render_block();assert!(engine.render_block().iter().flatten().all(|v|*v==0.));
    }
}

#[test]
fn player_help_can_replace_a_live_document_repeatedly(){
    use pd_runtime::{model::Patch,live::LiveDocument};
    let root=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../patches/extensions/else/Documentation");
    let source=std::fs::read_to_string(root.join("Help-files/player~-help.pd")).unwrap();
    let mut patch=Patch::parse(&source).unwrap();patch.ensure_ids(&mut 1);
    let mut engine=player("-loop stereo.wav 1");
    engine.search_path(&root.join("Extra-files")).unwrap();
    engine.search_path(&root.join("Extra-files/audio")).unwrap();
    for _ in 0..12 {
        engine.editor_load(LiveDocument::new(&patch,false,true),&root.join("Help-files")).unwrap();
        engine.editor_gops().unwrap();
        for _ in 0..16 {assert!(engine.render_block().iter().flatten().all(|v|v.is_finite()));}
        let prints=engine.take_prints();assert!(!prints.contains("couldn't create"),"{prints}");
    }
}

#[test]
fn argument_splitter_handles_final_symbols_and_empty_flags(){
    let child=b"#N canvas 0 0 300 200 12;#X obj 20 20 inlet;#X obj 20 70 else/args -;#X obj 20 120 outlet;#X connect 0 0 1 0;#X connect 1 0 2 0;";
    for args in ["file.wav", "-loop", "3 -speed 125 file.wav -loop", "3 -speed 125 file.wav"]{
        let parent=format!("#N canvas 0 0 400 300 12;#X obj 20 20 r control;#X obj 20 70 argprobe {args};#X obj 20 120 print split;#X connect 0 0 1 0;#X connect 1 0 2 0;");
        let mut engine=Engine::new(48000).unwrap();
        engine.load_assets("parent.pd",&[("parent.pd",parent.as_bytes()),("argprobe.pd",child.as_slice())]).unwrap();
        for _ in 0..64 {message(&mut engine,"bang",&[]);}
        let prints=engine.take_prints();assert!(!prints.contains("error:"),"{args}: {prints}");
        assert!(prints.contains("split:"),"{args}: {prints}");
        if args.ends_with("-loop"){assert!(prints.contains("split: -loop"),"{prints}");}
        if args.ends_with("file.wav"){assert!(prints.contains("file.wav"),"{prints}");}
    }
}
