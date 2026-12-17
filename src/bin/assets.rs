//! Stage self-contained editor support assets from this crate's package.
fn main()->std::io::Result<()> {
    let mut args=std::env::args().skip(1);
    let destination=std::path::PathBuf::from(args.next().expect("usage: gpui-pd-assets <destination> [--shared-runtime <URL relative to web/>]"));
    let runtime=match args.next().as_deref(){
        None=>None,
        Some("--shared-runtime")=>Some(args.next().expect("--shared-runtime requires a relative runtime URL")),
        Some(flag)=>panic!("Unknown option: {flag}"),
    };
    assert!(args.next().is_none(),"Unexpected asset staging argument");
    if runtime.is_none(){pd_runtime::web_assets::stage(destination.join("web"))?;}
    let files:&[(&str,&[u8])]=&[
        ("web/document-speech.js",include_bytes!("../../web/document-speech.js")),
        ("web/speech-worker.js",include_bytes!("../../web/speech-worker.js")),
        ("web/flite-speech.js",include_bytes!("../../web/flite-speech.js")),
        ("licenses/flite.txt",include_bytes!("../../public/licenses/flite.txt")),
        ("web/group.js",include_bytes!("../../web/group.js")),
        ("web/arrangement.js",include_bytes!("../../web/arrangement.js")),
        ("web/patch-folder.js",include_bytes!("../../web/patch-folder.js")),
        ("web/editor-host.js",include_bytes!("../../web/editor-host.js")),
        ("web/session-host.js",include_bytes!("../../web/session-host.js")),
        ("web/engine-module-cache.js",include_bytes!("../../web/engine-module-cache.js")),
        ("web/startup.js",include_bytes!("../../web/startup.js")),
        ("web/download-status.js",include_bytes!("../../web/download-status.js")),
        ("web/help-library.js",include_bytes!("../../web/help-library.js")),
        ("web/canvas-pan.js",include_bytes!("../../web/canvas-pan.js")),

        ("web/screenshot.js",include_bytes!("../../web/screenshot.js")),
        ("web/fullscreen.js",include_bytes!("../../web/fullscreen.js")),
        ("web/user-pointer.js",include_bytes!("../../web/user-pointer.js")),
        ("web/mcp-bridge.js",include_bytes!("../../web/mcp-bridge.js")),
        ("web/pd-worklet.js",include_bytes!("../../web/pd-worklet.js")),
        ("web/music-library.js",include_bytes!("../../web/music-library.js")),
        ("library/manifest.json",include_bytes!("../../public/library/core-manifest.json")),
        ("library/assets.bin",include_bytes!("../../public/library/core-assets.bin")),
        ("licenses/Pure-Data-BSD.txt",include_bytes!("../../public/licenses/Pure-Data-BSD.txt")),
        ("licenses/GPUI-Kit-Apache.txt",include_bytes!("../../public/licenses/GPUI-Kit-Apache.txt")),
        ("licenses/Fonts-OFL.txt",include_bytes!("../../public/licenses/Fonts-OFL.txt")),
        ("licenses/Bob-filter-NOTICE.txt",include_bytes!("../../public/licenses/Bob-filter-NOTICE.txt")),
        ("licenses/Ooura-FFT.txt",include_bytes!("../../public/licenses/Ooura-FFT.txt")),
    ];
    for(name,bytes)in files{
        let target=destination.join(name);std::fs::create_dir_all(target.parent().unwrap())?;
        if let Some(runtime)=runtime.as_ref().filter(|_| matches!(*name,"web/editor-host.js"|"web/engine-module-cache.js"|"web/pd-worklet.js")){
            let runtime=runtime.trim_end_matches('/');
            let source=std::str::from_utf8(bytes).expect("JavaScript asset must be UTF-8")
                .replace("'./engine/pd-engine.wasm'",&serde_json::to_string(&format!("{runtime}/engine/pd-engine.wasm")).unwrap())
                .replace("'./engine/pd-engine.js'",&serde_json::to_string(&format!("{runtime}/engine/pd-engine.js")).unwrap())
                .replace("'./live-engine.js'",&serde_json::to_string(&format!("{runtime}/live-engine.js")).unwrap());
            std::fs::write(target,source)?;
        }else{std::fs::write(target,bytes)?;}
    }
    println!("Staged Pd editor assets to {}",destination.display());Ok(())
}
