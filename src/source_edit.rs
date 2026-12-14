//! Reconcile source edits with live identities instead of reloading the engine.
use crate::model::Patch;
fn identities(next:&mut Patch,old:&Patch,counter:&mut u32){
    let mut used=vec![false;old.nodes.len()];let mut matches=vec![None;next.nodes.len()];
    // Match unchanged and moved objects first, then pair edited objects left
    // at the same index. Inserting a comment must not restart an oscillator.
    for exact in [true,false]{for(i,node)in next.nodes.iter().enumerate(){if matches[i].is_some(){continue;}if let Some(j)=old.nodes.iter().enumerate().position(|(j,n)|!used[j]&&if exact{n==node}else{n.kind==node.kind&&n.text==node.text}){matches[i]=Some(j);used[j]=true;}}}
    for(i,node)in next.nodes.iter().enumerate(){if matches[i].is_none()&&i<old.nodes.len()&&!used[i]&&old.nodes[i].kind==node.kind{matches[i]=Some(i);used[i]=true;}}
    next.ids=matches.iter().map(|j|j.and_then(|j|old.ids.get(j)).copied().unwrap_or(0)).collect();
    for(i,child)in &mut next.children{if let Some(previous)=matches[*i].and_then(|j|old.children.get(&j)){identities(child,previous,counter);}}
    next.ensure_ids(counter);
}
fn arrays(patch:&Patch,path:&str,out:&mut std::collections::BTreeMap<String,Vec<f32>>){
    for(i,data)in &patch.data{let name=if patch.nodes[*i].kind=="array"{crate::model::atoms(&patch.nodes[*i].text).first().cloned().unwrap_or_default()}else{patch.nodes[*i].text.clone()};out.insert(format!("{path}/{name}"),data.clone());}
    for(i,child)in &patch.children{arrays(child,&format!("{path}/{}",patch.nodes[*i].text),out);}
}
pub(crate) fn prepare(source:&str,baseline:&str,old:&Patch,counter:&mut u32)->Result<(Patch,bool),String>{
    let mut patch=Patch::parse(source)?;let baseline=Patch::parse(baseline)?;
    let(mut before,mut after)=(Default::default(),Default::default());arrays(&baseline,"",&mut before);arrays(&patch,"",&mut after);
    identities(&mut patch,old,counter);Ok((patch,before!=after))
}
/// A one-based Pd source line, expressed as a UTF-8 selection range.
pub(crate) fn line_range(source:&str,line:usize)->Option<std::ops::Range<usize>> {
    if line==0{return None}let mut offset=0;
    for (index,text) in source.split_inclusive('\n').enumerate(){if index+1==line{return Some(offset..offset+text.trim_end_matches(['\r','\n']).len())}offset+=text.len();}None
}
#[cfg(test)]mod tests{
    use super::*;
    #[test] fn source_line_navigation_uses_utf8_byte_offsets_and_rejects_missing_rows(){
        let source="#N canvas 0 0 100 100 12;\r\n#X text 1 2 caf\u{e9};\r\n#X obj 1 20 bang;\n";
        let range=line_range(source,2).unwrap();assert_eq!(&source[range],"#X text 1 2 caf\u{e9};");assert!(line_range(source,0).is_none());assert!(line_range(source,4).is_none());
    }
    #[test]fn source_insertions_keep_oscillator_and_nested_object_identities(){
        let mut old=Patch::parse("#N canvas 0 0 400 300 12;#X obj 20 20 osc~ 220;#N canvas 0 0 100 100 sub 0;#X obj 20 20 inlet;#X restore 20 80 pd sub;").unwrap();old.ensure_ids(&mut 1);let ids=old.ids.clone();let child=old.children[&1].ids.clone();
        let(next,_)=prepare(&old.source().replace("#X obj 20 20 osc~", "#X text 0 0 inserted;#X obj 20 20 osc~"),&old.source(),&old,&mut 100).unwrap();assert_eq!(&next.ids[1..],ids);assert_eq!(next.children[&2].ids,child);
    }
    #[test]fn array_restoration_follows_text_edits_not_live_plot_feedback(){
        let source="#N canvas 0 0 400 300 12;#X array wave 2 float 3;#A 0 0 1;#X obj 20 90 osc~ 220;";let mut old=Patch::parse(source).unwrap();old.ensure_ids(&mut 1);old.data.insert(0,vec![0.5,0.5]);
        assert!(!prepare(&source.replace("220","330"),source,&old,&mut 100).unwrap().1);
        assert!(prepare(&source.replace("#A 0 0 1","#A 0 1 0"),source,&old,&mut 100).unwrap().1);
        assert!(prepare("#N canvas 0 0 400 300 12;#X obj",source,&old,&mut 100).is_err());
    }
    #[cfg(feature="native-host")]
    #[test]fn source_comment_insertion_preserves_live_oscillator_phase(){
        let source="#N canvas 0 0 400 300 12;#X obj 20 20 osc~ 237;#X obj 20 80 dac~;#X connect 0 0 1 0;";
        let mut old=Patch::parse(source).unwrap();old.ensure_ids(&mut 1);
        let(mut a,mut b)=(pd_runtime::native::Engine::new(48000).unwrap(),pd_runtime::native::Engine::new(48000).unwrap());
        for engine in [&mut a,&mut b]{engine.editor_load(crate::live::LiveDocument::new(&old,false,true),&std::env::temp_dir()).unwrap();}
        for _ in 0..11{assert_eq!(a.render_block(),b.render_block());}
        let text=source.replace("#X obj 20 20 osc~", "#X text 0 0 inserted;#X obj 20 20 osc~").replace("connect 0 0 1 0","connect 1 0 2 0");
        let(next,arrays)=prepare(&text,source,&old,&mut 100).unwrap();a.editor_sync(crate::live::LiveDocument::new(&next,arrays,false),&std::env::temp_dir()).unwrap();
        for _ in 0..10{assert_eq!(a.render_block(),b.render_block());}
    }
}
