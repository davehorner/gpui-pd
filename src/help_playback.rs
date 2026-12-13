//! Ordered help audition state; the workspace owns host loading and DSP commands.
use std::time::Duration;
use web_time::Instant;
#[derive(Clone,serde::Serialize)]
pub(crate) struct Item { pub id:String, pub title:String }
pub(crate) struct Playback {
    pub items:Vec<Item>, pub index:usize, pub seconds:u64,
    pub active:bool, pub playing:bool, pub loading:bool, pub completed:bool,
    pub elapsed:Duration, clock:Option<Instant>, pub error:Option<String>,
}
impl Default for Playback {
    fn default()->Self{Self{items:vec![],index:0,seconds:15,active:false,playing:false,loading:false,completed:false,elapsed:Duration::ZERO,clock:None,error:None}}
}
impl Playback {
    pub fn open(&mut self,items:Vec<Item>,id:&str)->Result<(),String>{
        let index=items.iter().position(|i|i.id==id).ok_or("Help patch is not in the filtered results")?;
        self.items=items;self.index=index;self.active=true;self.playing=true;self.begin_load();Ok(())
    }
    pub fn current(&self)->Option<&Item>{self.items.get(self.index)}
    pub fn begin_load(&mut self){self.loading=true;self.completed=false;self.elapsed=Duration::ZERO;self.clock=None;self.error=None;}
    pub fn ready(&mut self,now:Instant){self.loading=false;self.clock=(self.active&&self.playing).then_some(now);}
    pub fn step(&mut self,delta:isize)->bool{
        let next=self.index as isize+delta;
        if next<0||next as usize>=self.items.len(){return false;}
        self.index=next as usize;self.begin_load();true
    }
    pub fn pause(&mut self,now:Instant){if let Some(clock)=self.clock.take(){self.elapsed+=now.saturating_duration_since(clock);}self.playing=false;}
    pub fn play(&mut self,now:Instant){self.playing=true;if !self.loading{self.clock=Some(now);}}
    pub fn back(&mut self,now:Instant){self.pause(now);self.active=false;}
    pub fn duration(&mut self,seconds:u64,now:Instant)->Result<(),String>{
        if !(1..=3600).contains(&seconds){return Err("Duration must be 1..3600 seconds".into());}
        self.seconds=seconds;self.elapsed=Duration::ZERO;self.completed=false;
        self.clock=(self.active&&self.playing&&!self.loading).then_some(now);Ok(())
    }
    /// True only when the current loaded patch has consumed its audition duration.
    pub fn tick(&mut self,now:Instant)->bool{
        if !self.active||!self.playing||self.loading{return false;}
        if let Some(clock)=self.clock.replace(now){self.elapsed+=now.saturating_duration_since(clock);}
        self.elapsed>=Duration::from_secs(self.seconds)
    }
    pub fn finish(&mut self){self.playing=false;self.clock=None;self.completed=true;self.elapsed=Duration::from_secs(self.seconds);}
}
#[cfg(test)]mod tests{
    use super::*;
    fn items()->Vec<Item>{["b","d","f"].into_iter().map(|id|Item{id:id.into(),title:id.into()}).collect()}
    #[test]fn filtered_order_boundaries_and_last_item_completion(){
        let mut p=Playback::default();p.open(items(),"d").unwrap();assert_eq!(p.index,1);assert!(p.step(1));assert_eq!(p.current().unwrap().id,"f");assert!(!p.step(1));assert!(p.step(-1));assert_eq!(p.current().unwrap().id,"d");p.finish();assert!(!p.playing);assert!(p.completed);
        assert!(p.open(items(),"excluded").is_err());
    }
    #[test]fn loading_and_pausing_do_not_consume_audition_time(){
        let now=Instant::now();let mut p=Playback::default();p.open(items(),"b").unwrap();p.duration(5,now).unwrap();assert!(!p.tick(now+Duration::from_secs(30)));p.ready(now+Duration::from_secs(30));p.pause(now+Duration::from_secs(32));assert_eq!(p.elapsed.as_secs(),2);assert!(!p.tick(now+Duration::from_secs(90)));p.play(now+Duration::from_secs(90));assert!(!p.tick(now+Duration::from_secs(92)));assert!(p.tick(now+Duration::from_secs(93)));p.back(now+Duration::from_secs(93));assert!(!p.tick(now+Duration::from_secs(200)));
    }
    #[test]fn duration_changes_reset_only_the_current_timer(){let now=Instant::now();let mut p=Playback::default();p.open(items(),"d").unwrap();p.ready(now);p.tick(now+Duration::from_secs(4));p.duration(30,now+Duration::from_secs(4)).unwrap();assert_eq!(p.index,1);assert!(p.elapsed.is_zero());assert!(!p.tick(now+Duration::from_secs(5)));assert!(p.duration(0,now).is_err());}
}
