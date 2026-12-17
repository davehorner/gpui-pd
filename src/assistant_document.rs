//! Auxiliary conversation document. Never serialized into a Pd patch or toured.
/// Paced tail following. Manual scrolling always takes priority over catching up.
#[derive(Clone)]
pub(crate) struct ReadableScroll{pub following:bool,last_tick:Option<web_time::Instant>,hold_until:Option<web_time::Instant>,last_written:Option<f32>,at_tail:bool,history_tail:Option<(f32,u8)>,history_follow:bool}
impl Default for ReadableScroll{fn default()->Self{Self{following:true,last_tick:None,hold_until:None,last_written:None,at_tail:true,history_tail:None,history_follow:false}}}
impl ReadableScroll{
    pub fn restore_history(&mut self){self.history_follow=true;self.following=true;self.last_tick=None;self.last_written=None;self.hold_until=None;self.history_tail=Some((-1.,0));}
    pub fn new_message(&mut self,now:web_time::Instant){if self.history_tail.is_some(){return;}self.history_follow=false;if self.following&&self.at_tail{self.hold_until=Some(now+std::time::Duration::from_secs(2));self.at_tail=false;}}
    pub fn resume(&mut self){self.following=true;self.last_written=None;self.last_tick=None;}
    pub fn manual_scroll(&mut self,offset:f32,max:f32){self.history_tail=None;self.history_follow=false;self.following=follows_latest(offset.clamp(-max.max(0.),0.),max);self.last_written=None;self.hold_until=None;}
    pub fn step(&mut self,offset:f32,max:f32,now:web_time::Instant)->(f32,bool){
        let tail=-max.max(0.);let offset=offset.clamp(tail,0.);
        if let Some((previous,stable))=self.history_tail{let stable=if (previous-max).abs()<0.5{stable+1}else{0};self.history_tail=if stable>=2{None}else{Some((max,stable))};self.at_tail=true;self.last_written=Some(tail);self.last_tick=Some(now);return(tail,self.history_tail.is_some());}
        if self.history_follow&&self.following{self.at_tail=true;self.last_written=Some(tail);self.last_tick=Some(now);return(tail,false);}
        if self.last_written.is_some_and(|last|(last-offset).abs()>2.){self.following=self.last_written.is_some_and(|last|offset<last)&&follows_latest(offset,max);if !self.following{self.hold_until=None;}}
        let dt=self.last_tick.map(|last|now.saturating_duration_since(last).as_secs_f32().min(0.1)).unwrap_or(0.);self.last_tick=Some(now);
        self.at_tail=(offset-tail).abs()<0.5;let pending=self.following&&!self.at_tail;
        let next=if pending&&!self.hold_until.is_some_and(|until|now<until){(offset-24.*dt).max(tail)}else{offset};
        self.last_written=Some(next);(next,pending)
    }
}
#[derive(Default,Clone)]
pub(crate) struct Document {
    pub reader:ReadableScroll,
    pub owner:String,
    pub visible:bool,
    pub from:usize,
    pub rows:Vec<(String,String)>,
    pub status:String,
    pub placement:Option<crate::tour_layout::Rect>,
    pub separate_row:bool,
    pub quick_prompt_started:bool,
    pub answered_question:Option<String>,
}
impl Document {
    pub fn question_key(&self)->Option<String>{let(role,text)=self.rows.last()?;if role!="assistant"||!confirmation_question(text){return None;}Some(format!("{}:{}:{text}",self.owner,self.rows.len()))}
    pub fn pending_question(&self)->Option<String>{self.question_key().filter(|key|self.answered_question.as_ref()!=Some(key))}
    pub fn take_auto_answer(&mut self,enabled:bool,ready:bool)->Option<String>{if !enabled||!ready{return None;}let key=self.pending_question()?;self.answered_question=Some(key.clone());Some(key)}
    pub fn open(&mut self,owner:String,from:usize){
        if !self.visible||self.owner!=owner{*self=Self{owner,visible:true,from,..Default::default()};}
    }
    pub fn sync(&mut self,owner:&str,rows:&[(String,String)],status:String,error:Option<&str>)->bool{
        if !self.visible{return false;}
        if self.owner!=owner{*self=Self::default();return true;}
        let mut rows=rows.iter().skip(self.from).filter(|(_,s)|!s.trim().is_empty()).cloned().collect::<Vec<_>>();
        if let Some(error)=error{rows.push(("system".into(),error.into()));}
        if rows==self.rows&&status==self.status{return false;}
        if !rows.is_empty()&&(self.rows.is_empty()||rows.len()<self.rows.len()){self.reader.restore_history();}else if rows.len()>self.rows.len(){self.reader.new_message(web_time::Instant::now());}
        self.rows=rows;self.status=status;true
    }
    pub fn state(&self)->serde_json::Value{serde_json::json!({"id":"assistant-conversation","kind":"auxiliary-document","owner":self.owner,"visible":self.visible,"tour_excluded":true,"saved_in_patch":false,"messages":self.rows.len(),"placement":self.placement,"separate_row":self.separate_row})}
}
/// Auto yes is for explicit offers, not open-ended questions or permission dialogs.
pub(crate) fn confirmation_question(text:&str)->bool{
    let tail=text.trim().trim_end_matches(['*','_','`']).trim().to_lowercase();
    if !tail.ends_with('?'){return false;}
    let question=tail.rsplit(['.','!','\n']).next().unwrap_or(&tail);
    ["shall i ","should i ","can i ","shall we ","would you like ","do you want ","want me to "].iter().any(|prefix|question.trim_start().starts_with(prefix))
}
/// Follow only when the reader is at the tail; scrolling back down resumes it.
pub(crate) fn follows_latest(offset:f32,max:f32)->bool{max.max(0.)+offset<=24.}
/// Chat may use clear space, but must never dominate the patch viewport.
pub(crate) fn bounded_placement(mut area:crate::tour_layout::Rect,viewport:crate::tour_layout::Rect,rows:&[(String,String)],status:&str)->Option<crate::tour_layout::Rect>{
    area[2]=area[2].min(viewport[2]*0.45).min(560.);
    area[3]=area[3].min(viewport[3]*0.45).min(360.);
    // Narrow slivers make controls overflow; use a bounded separate row instead.
    if area[2]<300.||area[3]<200.{return None;}
    Some(fit_contents(area,rows,status))
}
/// Content-sized panel inside the largest available clear area.
pub(crate) fn fit_contents(mut area:crate::tour_layout::Rect,rows:&[(String,String)],status:&str)->crate::tour_layout::Rect{
    let longest=rows.iter().flat_map(|(_,s)|s.lines()).map(|s|s.chars().count()).max().unwrap_or(0) as f32;
    let width=(longest*7.5+48.).max(350.).min(area[2]);
    let columns=((width-48.)/7.5).floor().max(1.);
    let body=rows.iter().map(|(_,text)|{
        let lines=text.lines().map(|s|(s.chars().count() as f32/columns).ceil().max(1.)).sum::<f32>();
        40.+lines*21.
    }).sum::<f32>();
    area[2]=width;area[3]=(166.+body+if status.is_empty(){0.}else{18.}).min(area[3]);area
}
#[cfg(test)]
mod tests {
    #[test]fn restored_history_skips_paced_scrolling_and_preserves_new_message_pacing(){
        use std::time::Duration;let now=web_time::Instant::now();let mut reader=ReadableScroll::default();reader.restore_history();
        reader.step(0.,0.,now);assert_eq!(reader.step(0.,4000.,now).0,-4000.);
        reader.step(-4000.,4000.,now);reader.step(-4000.,4000.,now);assert!(reader.history_tail.is_none());assert_eq!(reader.step(-4000.,4050.,now).0,-4050.);assert!(reader.following);reader.step(-4050.,4000.,now);
        reader.new_message(now);assert_eq!(reader.step(-4000.,4500.,now+Duration::from_secs(1)).0,-4000.);
        let next=reader.step(-4000.,4500.,now+Duration::from_secs(3)).0;assert!(next>=-4002.41&&next< -4000.);
        reader.restore_history();reader.manual_scroll(-100.,4500.);assert_eq!(reader.step(-100.,4500.,now+Duration::from_secs(4)).0,-100.);
    }
    #[test]fn readable_scroll_pauses_then_advances_at_a_bounded_pace(){
        use std::time::Duration;let start=web_time::Instant::now();let mut reader=ReadableScroll::default();reader.new_message(start);
        assert_eq!(reader.step(0.,500.,start).0,0.);assert_eq!(reader.step(0.,500.,start+Duration::from_millis(1900)).0,0.);
        let mut offset=reader.step(0.,500.,start+Duration::from_millis(2100)).0;assert!(offset<0.&&offset>=-2.41);
        for tick in 1..=60{offset=reader.step(offset,500.,start+Duration::from_millis(2100+tick*16)).0;}
        assert!(offset>=-26.&&offset<=-24.,"{offset}");let before=offset;offset=reader.step(offset,2000.,start+Duration::from_secs(100)).0;assert!(before-offset<=2.41,"A frame stall must not cause a catch-up jump");
    }
    #[test]fn readable_scroll_preserves_manual_position_until_the_tail_is_reached(){
        use std::time::Duration;let start=web_time::Instant::now();let mut reader=ReadableScroll::default();reader.manual_scroll(-100.,500.);assert!(!reader.following);reader.new_message(start);
        assert_eq!(reader.step(-100.,900.,start).0,-100.);assert_eq!(reader.step(-100.,900.,start+Duration::from_secs(10)).0,-100.);
        reader.manual_scroll(-900.,900.);assert!(reader.following);assert_eq!(reader.step(-900.,900.,start+Duration::from_secs(11)).0,-900.);
        reader.step(-890.,900.,start+Duration::from_secs(12));assert!(!reader.following,"Scrollbar drag away from the bottom pauses following");
    }
    use super::*;
    #[test]
    fn confirmation_controls_only_appear_for_unanswered_offers(){
        let mut doc=Document::default();doc.open("voice.pd".into(),0);
        doc.sync("voice.pd",&[("assistant".into(),"Shall I add those controls?".into())],"Ready".into(),None);
        assert!(doc.pending_question().is_some());
        assert!(doc.take_auto_answer(false,true).is_none());
        assert!(doc.take_auto_answer(true,false).is_none());
        assert!(doc.take_auto_answer(true,true).is_some());
        assert!(doc.pending_question().is_none());assert!(doc.take_auto_answer(true,true).is_none());
        doc.sync("voice.pd",&[("user".into(),"Yes".into())],"Working".into(),None);assert!(doc.pending_question().is_none());
        assert!(!confirmation_question("What frequency would you like?"));
        assert!(!confirmation_question("Shall I demonstrate? Done."));
        assert!(confirmation_question("The patch is ready. Would you like a demonstration?"));
    }
    #[test]
    fn long_conversations_leave_the_document_visible(){
        let rows=vec![("assistant".into(),"Long explanation. ".repeat(1000))];
        for view in [[0.,0.,1200.,800.],[0.,0.,800.,500.]]{
            let panel=bounded_placement(view,view,&rows,"").unwrap();
            assert!(panel[2]<=view[2]*0.45&&panel[3]<=view[3]*0.45);
        }
        assert!(bounded_placement([900.,0.,130.,600.],[0.,0.,1100.,600.],&rows,"").is_none());
        assert!(bounded_placement([0.,0.,360.,500.],[0.,0.,360.,500.],&rows,"").is_none());
    }
    #[test]
    fn grows_with_contents_and_preserves_manual_history_scrolling(){
        let area=[0.,0.,900.,600.];let short=fit_contents(area,&[("user".into(),"keep going".into())],"");
        assert!(short[2]<500.&&short[3]<250.);
        let long=fit_contents(area,&[("assistant".into(),"A long explanation. ".repeat(200))],"");assert_eq!(long[2],900.);assert_eq!(long[3],600.);
        assert!(follows_latest(-400.,400.));assert!(!follows_latest(-100.,400.));assert!(follows_latest(-390.,400.));
    }
    #[test]
    fn tracks_only_this_conversation_and_clears_on_document_change(){
        let mut doc=Document::default();doc.open("voice.pd".into(),1);
        let rows=vec![("user".into(),"old".into()),("user".into(),"Show me around".into()),("assistant".into(),"The trigger starts the voice.".into())];
        assert!(doc.sync("voice.pd",&rows,"Ready".into(),None));assert_eq!(doc.rows.len(),2);
        assert!(!doc.sync("voice.pd",&rows,"Ready".into(),None));
        assert_eq!(doc.state()["tour_excluded"],true);assert_eq!(doc.state()["saved_in_patch"],false);
        assert!(doc.sync("other.pd",&rows,String::new(),None));assert!(!doc.visible);
    }
}
