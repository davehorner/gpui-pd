use web_time::Instant;

#[derive(Default)]
pub(crate) struct OutputOverlay {
    pub lines: Vec<String>,
    updated: Option<Instant>,
    dismissed: bool,
}

impl OutputOverlay {
    pub fn show(&mut self, output: &[String], now: Instant) {
        if self.dismissed { return; }
        self.lines = output.iter().flat_map(|text| text.lines()).map(str::to_owned).collect();
        if self.lines.len() > 3 {
            self.lines.drain(..self.lines.len() - 3);
        }
        self.updated = (!self.lines.is_empty()).then_some(now);
    }

    pub fn dismiss(&mut self) {
        self.dismissed = true;
        self.lines.clear();
        self.updated = None;
    }

    pub fn new_document(&mut self) {
        *self = Self::default();
    }

    pub fn opacity(&self, now: Instant) -> f32 {
        let Some(updated) = self.updated else { return 0.; };
        let idle = now.duration_since(updated).as_secs_f32();
        (1. - (idle - 2.).max(0.) / 0.4).clamp(0., 1.)
    }

    pub fn fading(&self, now: Instant) -> bool {
        self.updated.is_some_and(|updated| now.duration_since(updated).as_secs_f32() >= 2.)
            && self.opacity(now) > 0.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dismiss_suppresses_future_output_until_a_new_document() {
        let mut overlay = OutputOverlay::default();
        let start = Instant::now();
        overlay.show(&["first".into()], start);
        overlay.dismiss();
        overlay.show(&["later output".into()], start + std::time::Duration::from_secs(1));
        assert!(overlay.lines.is_empty());
        assert_eq!(overlay.opacity(start + std::time::Duration::from_secs(1)), 0.);
        overlay.show(&[], start + std::time::Duration::from_secs(2));
        overlay.show(&["same document".into()], start + std::time::Duration::from_secs(3));
        assert!(overlay.lines.is_empty());
        overlay.new_document();
        overlay.show(&["another document".into()], start + std::time::Duration::from_secs(4));
        assert_eq!(overlay.lines, ["another document"]);
        assert_eq!(overlay.opacity(start + std::time::Duration::from_secs(4)), 1.);
    }

    #[test]
    fn retains_three_physical_lines_and_fades_after_two_idle_seconds() {
        let mut overlay = OutputOverlay::default();
        let start = Instant::now();
        overlay.show(&["one\ntwo".into(), "three\nfour".into()], start);
        assert_eq!(overlay.lines, ["two", "three", "four"]);
        assert_eq!(overlay.opacity(start + std::time::Duration::from_secs(2)), 1.);
        assert!(!overlay.fading(start + std::time::Duration::from_secs(1)));
        assert!(overlay.fading(start + std::time::Duration::from_secs(2)));
        let fading = overlay.opacity(start + std::time::Duration::from_millis(2200));
        assert!((fading - 0.5).abs() < 0.01);
        assert_eq!(overlay.opacity(start + std::time::Duration::from_secs(3)), 0.);
        overlay.show(&["fresh".into()], start + std::time::Duration::from_secs(3));
        assert_eq!(overlay.opacity(start + std::time::Duration::from_secs(4)), 1.);
        overlay.show(&[], start + std::time::Duration::from_secs(4));
        assert_eq!(overlay.opacity(start + std::time::Duration::from_secs(4)), 0.);
    }
}
