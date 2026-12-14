//! References to real canvas objects and their canonical, live Source records.
use crate::model::Patch;
#[derive(Clone,Default,serde::Serialize)]
pub(crate) struct Scene {
    pub objects:Vec<Object>,
    pub lines:Vec<SourceLine>,
    pub file:String,
}
impl Scene {pub fn display_lines(&self)->Vec<SourceLine>{self.lines.iter().filter(|line|!line.text.trim().is_empty()).cloned().collect()}}
#[derive(Clone,serde::Serialize)]
pub(crate) struct Object {pub id:u32,pub index:usize,pub bounds:[f32;4],pub text:String}
#[derive(Clone,serde::Serialize)]
pub(crate) struct SourceLine {pub line:Option<usize>,pub text:String}
#[derive(Default)]
struct Frame {path:Vec<usize>,node:usize,wire:usize}
pub(crate) fn source_lines(root:&Patch,path:&[usize],objects:&[usize],wires:&[usize])->Vec<SourceLine>{
    let mut stack=Vec::<Frame>::new();let mut result=vec![];
    for (number,text) in root.source().lines().enumerate(){
        if text.starts_with("#N canvas "){
            let path=stack.last().map(|p|{let mut path=p.path.clone();path.push(p.node);path}).unwrap_or_default();
            stack.push(Frame{path,..Default::default()});continue;
        }
        if text.starts_with("#X restore "){stack.pop();}
        let Some(frame)=stack.last_mut()else{continue};
        let kind=text.split_whitespace().nth(1).unwrap_or("");
        if text.starts_with("#X ")&&matches!(kind,"obj"|"msg"|"text"|"floatatom"|"symbolatom"|"listbox"|"array"|"scalar"|"restore"){
            if frame.path==path&&objects.contains(&frame.node){result.push(SourceLine{line:Some(number+1),text:text.into()});}
            frame.node+=1;
        }else if text.starts_with("#X connect "){
            if frame.path==path&&wires.contains(&frame.wire){result.push(SourceLine{line:Some(number+1),text:text.into()});}
            frame.wire+=1;
        }
    }
    result
}
pub(crate) fn object(patch:&Patch,index:usize)->Object{
    let n=&patch.nodes[index];let(w,h)=patch.dimensions(index);
    Object{id:patch.ids.get(index).copied().unwrap_or(0),index,bounds:[n.x,n.y,w,h],text:n.text.clone()}
}
pub(crate) fn hit(objects:&[Object],point:[f32;2],margin:f32)->Option<usize>{
    objects.iter().enumerate().filter_map(|(i,o)|{
        let[x,y,w,h]=o.bounds;let dx=(x-point[0]).max(0.).max(point[0]-x-w);let dy=(y-point[1]).max(0.).max(point[1]-y-h);
        let distance=dx.hypot(dy);(distance<=margin).then_some((i,distance,w*h))
    }).min_by(|a,b|a.1.total_cmp(&b.1).then(a.2.total_cmp(&b.2))).map(|v|v.0)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn empty_source_records_do_not_reserve_ribbon_rows(){
        let mut s=Scene::default();s.lines=vec![SourceLine{line:Some(21),text:" ".into()},SourceLine{line:None,text:"".into()}];assert!(s.display_lines().is_empty());s.lines.push(SourceLine{line:Some(22),text:"#X obj 0 0 bang;".into()});assert_eq!(s.display_lines().len(),1);
    }
    #[test]
    fn references_follow_nested_records_arrays_and_restore_indices(){
        let source="#N canvas 0 0 500 400 12;#X obj 10 10 inlet;#N canvas 0 0 200 100 child 0;#X array wave 2 float 3;#A 0 0 1;#X obj 10 10 outlet;#X restore 30 40 pd child;#X obj 10 90 outlet;#X connect 0 0 2 0;";
        let p=Patch::parse(source).unwrap();let canonical=p.source();
        for (path,objects,wires) in [(vec![],vec![1,2],vec![0]),(vec![1],vec![0,1],vec![])]{
            let lines=source_lines(&p,&path,&objects,&wires);
            assert_eq!(lines.len(),objects.len()+wires.len());
            for line in &lines{assert_eq!(canonical.lines().nth(line.line.unwrap()-1),Some(line.text.as_str()));}
            if path.is_empty(){assert!(lines[0].text.starts_with("#X restore"));}else{assert!(lines[0].text.starts_with("#X array"));}
        }
    }
    #[test]
    fn point_prefers_the_actual_control_over_a_large_parent(){
        let o=|id,bounds|Object{id,index:0,bounds,text:String::new()};
        let objects=[o(1,[0.,0.,200.,200.]),o(2,[20.,20.,30.,30.])];
        assert_eq!(hit(&objects,[25.,25.],8.),Some(1));assert_eq!(hit(&objects,[500.,500.],8.),None);
    }
}
