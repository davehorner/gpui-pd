//! Console deltas and error notices shared by the editor and assistant.
use serde::{Deserialize, Serialize};
#[derive(Clone, Default, Deserialize, Serialize)]
pub(crate) struct Snapshot {
    pub generation: u64,
    pub revision: u64,
    pub lines: Vec<String>,
}
impl Snapshot {
    pub fn parse(text: &str) -> Result<Self, String> {
        if let Ok(lines) = serde_json::from_str::<Vec<String>>(text) {
            return Ok(Self {
                revision: lines.len() as u64,
                lines,
                ..Default::default()
            });
        }
        serde_json::from_str(text).map_err(|e| e.to_string())
    }
}
pub(crate) fn is_error(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    text.contains("error:")
        || text.contains("couldn't create")
        || text.contains("connection failed")
        || text.contains("can't take multichannel inputs")
}
#[derive(Default)]
pub(crate) struct Watch {
    previous: Option<Snapshot>,
}
impl Watch {
    pub fn observe(&mut self, next: Snapshot) -> Vec<String> {
        let start = match &self.previous {
            Some(old) if old.generation == next.generation => {
                if next.revision > old.revision {
                    next.lines.len().saturating_sub(
                        (next.revision - old.revision).min(next.lines.len() as u64) as usize,
                    )
                } else if next.lines.starts_with(&old.lines) {
                    old.lines.len()
                } else {
                    (0..=old.lines.len().min(next.lines.len()))
                        .rev()
                        .find(|n| old.lines[old.lines.len() - n..] == next.lines[..*n])
                        .unwrap_or(0)
                }
            }
            _ => 0,
        };
        let mut errors = vec![];
        for (i, line) in next.lines.iter().enumerate().skip(start) {
            if is_error(line) {
                if i > 0
                    && next.lines[i - 1].starts_with("verbose(")
                    && !errors.contains(&next.lines[i - 1])
                {
                    errors.push(next.lines[i - 1].clone());
                }
                if errors.last() != Some(line) {
                    errors.push(line.clone());
                }
            }
        }
        self.previous = Some(next);
        errors
    }
}
// Retire old diagnostics only after a correction has remained quiet.
#[derive(Default)]
pub(crate) struct Recovery { pending:Option<(web_time::Instant,u64)> }
impl Recovery {
    pub fn begin(&mut self,now:web_time::Instant,revision:u64){self.pending=Some((now+std::time::Duration::from_secs(2),revision));}
    pub fn clear(&mut self){self.pending=None;}
    pub fn pending(&self)->bool{self.pending.is_some()}
    pub fn resolved(&mut self,now:web_time::Instant,revision:u64)->bool{
        let Some((deadline,old))=self.pending else{return false;};
        if old!=revision{self.clear();return false;}
        if now<deadline{return false;}
        self.clear();true
    }
}
#[derive(Clone, Default)]
pub(crate) struct Overlay {
    pub messages: Vec<(String, usize)>,
}
impl Overlay {
    pub fn push(&mut self, text: &str) {
        if !is_error(text) {
            return;
        }
        let text = text.chars().take(2048).collect::<String>();
        if let Some((last, count)) = self.messages.last_mut().filter(|(last, _)| last == &text) {
            let _ = last;
            *count += 1;
        } else {
            self.messages.push((text, 1));
            if self.messages.len() > 3 {
                self.messages.remove(0);
            }
        }
    }
    pub fn clear(&mut self) {
        self.messages.clear()
    }
    pub fn visible(&self) -> bool {
        !self.messages.is_empty()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn snapshot(g: u64, r: u64, lines: &[&str]) -> Snapshot {
        Snapshot {
            generation: g,
            revision: r,
            lines: lines.iter().map(|s| s.to_string()).collect(),
        }
    }
    #[test]
    fn errors_are_reported_once_but_repeated_new_occurrences_are_not_lost() {
        let mut w = Watch::default();
        let s = snapshot(0, 1, &["error: broken"]);
        assert_eq!(w.observe(s.clone()), ["error: broken"]);
        assert!(w.observe(s).is_empty());
        assert_eq!(
            w.observe(snapshot(0, 2, &["error: broken"])),
            ["error: broken"]
        );
    }
    #[test]
    fn console_rotation_and_document_changes_keep_correct_context() {
        let mut w = Watch::default();
        w.observe(snapshot(0, 2, &["print: old", "print: fine"]));
        assert_eq!(
            w.observe(snapshot(
                0,
                4,
                &["verbose(0): missing~", "error: ... couldn't create"]
            )),
            ["verbose(0): missing~", "error: ... couldn't create"]
        );
        assert_eq!(
            w.observe(snapshot(1, 5, &["error: new patch"])),
            ["error: new patch"]
        );
    }
    #[test]
    fn correction_only_clears_after_a_quiet_observation_window(){
        let now=web_time::Instant::now();let mut recovery=Recovery::default();
        recovery.begin(now,10);assert!(!recovery.resolved(now,10));
        assert!(!recovery.resolved(now+std::time::Duration::from_secs(3),11));
        assert!(!recovery.pending());
        recovery.begin(now,11);assert!(recovery.resolved(now+std::time::Duration::from_secs(3),11));
        assert!(!recovery.resolved(now+std::time::Duration::from_secs(4),11));
    }
    #[test]
    fn routine_output_does_not_raise_an_overlay() {
        let mut o = Overlay::default();
        o.push("DSP on");
        o.push("value: 42");
        assert!(!o.visible());
        for _ in 0..5 {
            o.push("error: broken");
        }
        assert_eq!(o.messages.len(), 1);
        assert_eq!(o.messages[0].1, 5);
        o.clear();
        assert!(!o.visible());
        o.push("error: again");
        assert!(o.visible());
    }
}
