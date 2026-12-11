//! Host-owned song data. The runtime ships no application music catalog.
#[derive(Clone,Copy,Debug)]
pub struct Song {pub id:&'static str,pub title:&'static str,pub patch:&'static str,pub timeline:&'static [u8],pub duration_seconds:f32}
pub struct Asset {pub name:&'static str,pub bytes:&'static [u8]}
pub struct Catalog {pub songs:&'static [Song],pub assets:&'static [Asset],pub asset_hash:&'static str}
