//! Explicit browser asset staging; no npm and no runtime network dependency.

pub const FILES: &[(&str,&[u8])] = &[
        ("player.js",include_bytes!("../web/player.js")),
        ("midi-worklet.js",include_bytes!("../web/midi-worklet.js")),
        ("live-engine.js",include_bytes!("../web/live-engine.js")),
        ("engine/pd-engine.js",include_bytes!("../web/engine/pd-engine.js")),
        ("engine/pd-engine.wasm",include_bytes!("../web/engine/pd-engine.wasm")),
        ("engine/provenance.json",include_bytes!("../web/engine/provenance.json")),
        ("patches/midi.pd",include_bytes!("../patches/midi.pd")),
        ("patches/emidi-voice.pd",include_bytes!("../patches/emidi-voice.pd")),
        ("LICENSE-PD.txt",include_bytes!("../LICENSE-PD.txt")),
        ("LICENSE-FFT.txt",include_bytes!("../LICENSE-FFT.txt")),
    ];
pub fn stage(destination: impl AsRef<std::path::Path>) -> std::io::Result<()> {
    let destination=destination.as_ref();
    for (name,bytes) in FILES {
        let target=destination.join(name);std::fs::create_dir_all(target.parent().unwrap())?;std::fs::write(target,bytes)?;
    }
    Ok(())
}
