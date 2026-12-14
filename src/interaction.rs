//! Semantic control discovery and recording. No screen coordinates or upstream edits.
use crate::model::{Node, Patch};
use serde_json::{json, Value};

pub(crate) fn actions(node:&Node)->Vec<&'static str> {
    if node.kind=="msg" { return vec!["bang"]; }
    if node.kind=="floatatom" { return vec!["value"]; }
    match node.widget().map(|w|w.name).as_deref() {
        Some("bng")=>vec!["bang"],
        Some("tgl")=>vec!["toggle","value"],
        Some("hsl"|"vsl"|"hradio"|"vradio"|"nbx"|"knob"|"numbox~")=>vec!["value"],
        Some("keyboard")=>vec!["note"],
        Some("pad"|"slider2d"|"circle")=>vec!["pointer"],
        // Text editors, file dialogs, arrays and popmenus need dedicated drivers.
        _=>vec![],
    }
}
pub(crate) fn control(node:&Node,id:u32,path:&[usize],index:Option<usize>,value:f32)->Value {
    let widget=node.widget();
    json!({"id":id,"path":path,"index":index,"kind":node.kind,"text":node.text,
        "actions":actions(node),"value":value,"low":widget.as_ref().map(|w|w.low),
        "high":widget.as_ref().map(|w|w.high),"label":widget.as_ref().map(|w|&w.label)})
}
pub(crate) fn inventory(patch:&Patch)->Value {
    fn visit(p:&Patch,path:&mut Vec<usize>,out:&mut Vec<Value>){
        for (i,n) in p.nodes.iter().enumerate(){
            if n.actionable(){out.push(control(n,p.ids[i],path,Some(i),n.widget().map(|w|w.initial).unwrap_or(0.)));}
            if let Some(child)=p.children.get(&i){path.push(i);visit(child,path,out);path.pop();}
        }
    }
    let mut result=vec![];visit(patch,&mut vec![],&mut result);json!(result)
}

pub(crate) struct Recorder {
    pub active:bool, start:web_time::Instant, pub events:Vec<Value>, pub dropped:usize,
}
impl Default for Recorder {
    fn default()->Self{Self{active:false,start:web_time::Instant::now(),events:vec![],dropped:0}}
}
impl Recorder {
    pub fn clear(&mut self){self.start=web_time::Instant::now();self.events.clear();self.dropped=0;}
    pub fn push(&mut self,mut event:Value){
        if !self.active{return;}
        if self.events.len()>=4096{self.dropped+=1;return;}
        event["elapsed_ms"]=json!(self.start.elapsed().as_millis() as u64);
        self.events.push(event);
    }
}

#[cfg(test)]mod tests{
    use super::*;
    #[test]fn discovery_keeps_nested_paths_and_distinguishes_unsupported_controls(){
        let mut p=Patch::parse("#N canvas 0 0 400 300 12;\n#X msg 10 10 bang;\n#N canvas 0 0 200 200 child 0;\n#X floatatom 10 10 5 0 0 0 - - -;\n#X restore 10 50 pd child;\n#X obj 10 90 cnv 15 100 60;\n").unwrap();
        p.ensure_ids(&mut 1);let rows=inventory(&p);let rows=rows.as_array().unwrap();
        assert_eq!(rows.len(),2);assert_eq!(rows[1]["path"],json!([1]));
        assert_eq!(rows[0]["actions"],json!(["bang"]));assert_eq!(rows[1]["actions"],json!(["value"]));
    }
    #[test]fn recording_is_opt_in_and_bounded(){let mut r=Recorder::default();r.push(json!({}));assert!(r.events.is_empty());r.active=true;for _ in 0..4098{r.push(json!({}));}assert_eq!(r.events.len(),4096);assert_eq!(r.dropped,2);r.clear();assert_eq!(r.dropped,0);}
}
