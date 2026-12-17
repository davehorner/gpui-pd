//! Editable Pd comments for narration; appended so existing object indices stay stable.
use crate::model::{Node, Patch};
pub(crate) fn comment(
    patch: &Patch,
    text: &str,
    viewport: [f32; 4],
) -> Result<Option<(Node, usize)>, String> {
    if text.len() > 16384 {
        return Err("Narration exceeds 16384 bytes".into());
    }
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Ok(None);
    }
    let mut escaped = String::new();
    for c in text.chars() {
        if matches!(c, '\\' | ';' | ',' | '$') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    if patch
        .nodes
        .iter()
        .any(|n| n.kind == "text" && n.text == escaped)
    {
        return Ok(None);
    }
    let [left, top, width, height] = viewport;
    let columns = (((width - 32.).max(120.) * 0.55 / 8.) as usize).clamp(16, 52);
    let mut scratch = Patch::empty("narration");
    scratch.nodes.push(Node {
        kind: "text".into(),
        x: 0.,
        y: 0.,
        text: escaped.clone(),
    });
    scratch.trailing.insert(0, vec![format!("#X f {columns}")]);
    let (w, h) = scratch.dimensions(0);
    let occupied: Vec<_> = patch
        .nodes
        .iter()
        .enumerate()
        .map(|(i, n)| {
            let (w, h) = patch.dimensions(i);
            [n.x - 8., n.y - 8., w + 16., h + 16.]
        })
        .collect();
    let mut location = None;
    let max_y = top + (height - h - 12.).max(12.);
    let max_x = left + (width - w - 12.).max(12.);
    'rows: for row in 0..40 {
        let y = top + 12. + row as f32 * 20.;
        if y > max_y {
            break;
        }
        for x in [max_x, left + 12., left + (width - w) / 2.] {
            if x < left || x + w > left + width {
                continue;
            }
            if occupied
                .iter()
                .all(|r| x + w < r[0] || x > r[0] + r[2] || y + h < r[1] || y > r[1] + r[3])
            {
                location = Some((x, y));
                break 'rows;
            }
        }
    }
    let (x, y) = location.unwrap_or_else(|| {
        (
            left + 12.,
            patch
                .nodes
                .iter()
                .enumerate()
                .map(|(i, n)| n.y + patch.dimensions(i).1)
                .fold(top, f32::max)
                + 24.,
        )
    });
    Ok(Some((
        Node {
            kind: "text".into(),
            x: x.max(0.),
            y: y.max(0.),
            text: escaped,
        },
        columns,
    )))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn appends_escaped_roundtrippable_text_without_reindexing() {
        let mut p=Patch::parse("#N canvas 0 0 600 400 12;\n#X obj 20 20 osc~ 440;\n#X obj 20 60 dac~;\n#X connect 0 0 1 0;\n").unwrap();
        let old = p.nodes.clone();
        let wires = p.wires.clone();
        let (n, columns) = comment(
            &p,
            "Read this, then stop; not a new #X obj.",
            [0., 0., 600., 400.],
        )
        .unwrap()
        .unwrap();
        let raw = n.text.clone();
        assert!(!raw.starts_with("Narration:"));
        p.nodes.push(n);
        p.trailing.insert(2, vec![format!("#X f {columns}")]);
        let q = Patch::parse(&p.source()).unwrap();
        assert_eq!(&q.nodes[..2], &old);
        assert_eq!(q.wires, wires);
        assert_eq!(q.nodes[2].text, raw);
        assert!(
            comment(
                &q,
                "Read this, then stop; not a new #X obj.",
                [0., 0., 600., 400.]
            )
            .unwrap()
            .is_none()
        );
    }
    #[test]
    fn narration_does_not_cover_existing_nodes() {
        let p = Patch::parse("#N canvas 0 0 600 400 12;\n#X obj 20 20 osc~ 440;\n").unwrap();
        let (n, _) = comment(&p, "Spoken words", [0., 0., 600., 400.])
            .unwrap()
            .unwrap();
        assert!(n.x > 200.);
    }
}

/// One reusable tour annotation, never a saved or indexed Pd object.
#[derive(Default)]
pub(crate) struct Transient{pub thinking:bool,pub narration:String,pub progress:String,deadline:Option<web_time::Instant>}
pub(crate) fn reading_time(text:&str)->std::time::Duration{std::time::Duration::from_millis((text.split_whitespace().count() as u64*220).clamp(1000,12000))}
impl Transient{
    pub fn set_narration(&mut self,text:&str,voice:bool){
        self.narration=text.trim().into();
        self.deadline=if self.narration.is_empty(){None}else{Some(web_time::Instant::now()+if voice{std::time::Duration::from_millis(300)}else{reading_time(text)})};
    }
    pub fn finished(&self)->bool{!self.narration.is_empty()&&self.deadline.is_some_and(|d|web_time::Instant::now()>=d)}
    pub fn text(&self,speaking:bool)->Option<&str>{self.text_at(speaking,web_time::Instant::now())}
    fn text_at(&self,speaking:bool,now:web_time::Instant)->Option<&str>{
        if !self.narration.is_empty()&&(speaking||self.deadline.is_some_and(|d|now<d)){Some(&self.narration)}
        else if !self.progress.is_empty(){Some(&self.progress)}
        else if self.thinking{Some("Thinking...")}
        else{None}
    }
}
#[cfg(test)]
mod transient_tests{
    use super::*;
    #[test]
    fn silent_narration_is_visible_for_reading_and_progress_is_a_summary(){
        let mut c=Transient::default();c.progress="Inspecting the current patch".into();
        c.set_narration("This is the trigger.",false);
        let now=web_time::Instant::now();assert_eq!(c.text_at(false,now),Some("This is the trigger."));
        assert_eq!(c.text_at(false,now+std::time::Duration::from_secs(20)),Some("Inspecting the current patch"));
        assert!(reading_time("Short text").as_millis()>=1000);
        assert!(reading_time(&"word ".repeat(200)).as_secs()<=12);
    }
    #[test]
    fn only_displays_narration_while_speaking_and_thinking_while_waiting(){
        let mut c=Transient::default();assert_eq!(c.text(false),None);
        c.thinking=true;assert_eq!(c.text(false),Some("Thinking..."));
        c.thinking=false;c.narration="This is the trigger.".into();
        assert_eq!(c.text(true),Some("This is the trigger."));assert_eq!(c.text(false),None);
        c.thinking=true;assert_eq!(c.text(true),Some("This is the trigger."));assert_eq!(c.text(false),Some("Thinking..."));
        c.narration.clear();c.thinking=false;assert_eq!(c.text(false),None);
    }
}
