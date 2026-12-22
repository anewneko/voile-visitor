#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Zoom(u16);

impl Zoom {
    pub(crate) const MIN: u16 = 50;
    pub(crate) const MAX: u16 = 200;
    pub(crate) const STEP: u16 = 10;
    pub(crate) const DEFAULT: Self = Self(100);

    pub(crate) fn from_percent(percent: u16) -> Self {
        let rounded = (percent.saturating_add(Self::STEP / 2) / Self::STEP) * Self::STEP;
        Self(rounded.clamp(Self::MIN, Self::MAX))
    }

    pub(crate) fn percent(self) -> u16 {
        self.0
    }

    pub(crate) fn is_default(self) -> bool {
        self == Self::DEFAULT
    }

    pub(crate) fn larger(self) -> Self {
        Self::from_percent(self.0.saturating_add(Self::STEP))
    }

    pub(crate) fn smaller(self) -> Self {
        Self::from_percent(self.0.saturating_sub(Self::STEP))
    }

    pub(crate) fn factor(self) -> f32 {
        f32::from(self.0) / 100.0
    }

    pub(crate) fn scale(self, value: f32) -> f32 {
        value * self.factor()
    }

    pub(crate) fn label(self) -> String {
        format!("{}%", self.0)
    }
}

impl Default for Zoom {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::Zoom;

    #[test]
    fn steps_by_ten_percent_between_fifty_and_two_hundred() {
        let mut zoom = Zoom::DEFAULT;
        let mut seen = vec![zoom.percent()];
        for _ in 0..12 {
            zoom = zoom.larger();
            seen.push(zoom.percent());
        }
        assert_eq!(
            seen,
            [
                100, 110, 120, 130, 140, 150, 160, 170, 180, 190, 200, 200, 200
            ]
        );
        for _ in 0..20 {
            zoom = zoom.smaller();
        }
        assert_eq!(zoom.percent(), 50);
        assert_eq!(zoom.smaller().percent(), 50);
    }

    #[test]
    fn stored_percentages_are_clamped_and_rounded_to_a_step() {
        assert_eq!(Zoom::from_percent(0).percent(), 50);
        assert_eq!(Zoom::from_percent(999).percent(), 200);
        assert_eq!(Zoom::from_percent(124).percent(), 120);
        assert_eq!(Zoom::from_percent(125).percent(), 130);
        assert_eq!(Zoom::from_percent(u16::MAX).percent(), 200);
    }

    #[test]
    fn scales_lengths_and_labels_itself() {
        let zoom = Zoom::from_percent(150);
        assert!((zoom.scale(16.0) - 24.0).abs() < f32::EPSILON);
        assert_eq!(zoom.label(), "150%");
        assert!(Zoom::default().is_default());
        assert!(!zoom.is_default());
    }
}
