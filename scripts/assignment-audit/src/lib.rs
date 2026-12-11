use wasm_bindgen::prelude::*;
use std::cell::RefCell;
thread_local!{static PLAYER:RefCell<e_midi::browser::Player>=RefCell::new(Default::default());}
#[wasm_bindgen]
pub fn catalog()->String {serde_json::to_string(&e_midi::pd::SONGS.iter().map(|s|serde_json::json!({"id":s.id,"patch":s.patch,"title":s.title})).collect::<Vec<_>>()).unwrap()}
#[wasm_bindgen]
pub fn assign(index:usize)->Result<(),JsValue>{
    let entry=e_midi::portable::embedded_songs().get(e_midi::pd::MIDI_SONGS+index).ok_or_else(||JsValue::from_str("Unknown entry"))?;
    let song=e_midi::portable::AssignedSong::new(entry.filename,entry.source_bytes()).map_err(|e|JsValue::from_str(&e.to_string()))?;
    assert!(song.assets.is_empty());
    PLAYER.with(|p|p.borrow_mut().assign(song)).map_err(|e|JsValue::from_str(&e.to_string()))
}
#[wasm_bindgen]
pub fn snapshot()->String {PLAYER.with(|p|{let mut p=p.borrow_mut();p.poll();let v=p.meters();serde_json::json!({"playing":p.playing,"muted":p.muted,"volume":p.volume,"status":p.status,"rms":v.rms,"peak":v.peak}).to_string()})}
#[wasm_bindgen]
pub fn mute(){PLAYER.with(|p|p.borrow_mut().mute());}
#[wasm_bindgen]
pub fn toggle(){PLAYER.with(|p|p.borrow_mut().toggle());}
#[wasm_bindgen]
pub fn volume(delta:i16){PLAYER.with(|p|p.borrow_mut().change_volume(delta));}
