//! Shared ELSE media is resolved lazily, never copied into upstream lessons.
pub(crate) fn needs_else_audio(source:&str,exists:impl Fn(&str)->bool)->bool{
    let Ok(patch)=crate::model::Patch::parse(source)else{return false;};
    fn visit(p:&crate::model::Patch,exists:&impl Fn(&str)->bool)->bool{
        p.nodes.iter().filter(|n|matches!(n.kind.as_str(),"obj"|"msg")).any(|n|crate::model::atoms(&n.text).iter().any(|s|matches!(s.as_str(),"voice.wav"|"stereo.wav")&&!exists(s)))||p.children.values().any(|p|visit(p,exists))
    }visit(&patch,&exists)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn only_missing_named_companions_trigger_the_lazy_library(){let source="#N canvas 0 0 200 200 12;#X obj 20 20 symbol voice.wav;";assert!(needs_else_audio(source,|_|false));assert!(!needs_else_audio(source,|_|true));assert!(!needs_else_audio(&source.replace("voice.wav","user.wav"),|_|false));}
}
