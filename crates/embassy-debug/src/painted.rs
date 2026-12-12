//! Refresh bookkeeping for a display owner that waits for BUSY.

/// The captured view from the last completed paint, while it is safe to reuse.
/// An attempted paint invalidates it until both BUSY edges have been observed.
pub struct PaintedView<V> {
    last: Option<V>,
}

impl<V> Default for PaintedView<V> {
    fn default() -> Self {
        Self { last: None }
    }
}

impl<V: Eq> PaintedView<V> {
    /// Return the completed view while it is valid as a comparison frame.
    /// Read it before [`Self::begin`] invalidates it for a new paint.
    #[must_use]
    pub fn last(&self) -> Option<&V> {
        self.last.as_ref()
    }

    /// Skip a request that matches the completed view. Otherwise clear the
    /// cached view before any SPI writes so a failed paint can be retried.
    pub fn begin(&mut self, requested: &V) -> bool {
        if self.last.as_ref() == Some(requested) {
            return false;
        }
        self.invalidate();
        true
    }

    /// Record the same view that supplied the pixels, after BUSY clears.
    pub fn complete(&mut self, painted: V) {
        self.last = Some(painted);
    }

    /// Require a paint on the next request, even if its pixels match.
    pub fn invalidate(&mut self) {
        self.last = None;
    }
}

#[cfg(test)]
mod tests {
    use super::PaintedView;

    #[test]
    fn boot_paints_and_duplicate_requests_skip() {
        let mut display = PaintedView::default();
        assert!(display.begin(&"pair idle"));
        display.complete("pair idle");
        assert!(!display.begin(&"pair idle"));
        assert!(!display.begin(&"pair idle"));
        assert!(display.begin(&"targets"));
    }

    #[test]
    fn completing_a_view_keeps_a_change_that_arrived_during_busy() {
        let mut display = PaintedView::default();
        let mut requested = ("targets", 0, "portrait");
        let captured = requested;
        assert!(display.begin(&captured));
        requested.1 = 1;
        display.complete(captured);

        assert!(display.begin(&requested));
        display.complete(requested);
        assert!(!display.begin(&requested));
        assert!(display.begin(&("targets", 1, "landscape")));
    }

    #[test]
    fn resume_and_shutdown_can_force_the_same_view() {
        let mut display = PaintedView::default();
        display.complete("splash");
        for _ in 0..2 {
            display.invalidate();
            assert!(display.begin(&"splash"));
            display.complete("splash");
        }
    }

    #[test]
    fn a_failed_paint_allows_a_retry_or_a_return_to_the_previous_view() {
        let mut display = PaintedView::default();
        display.complete("targets");
        assert_eq!(display.last().copied(), Some("targets"));
        assert!(!display.begin(&"targets"));
        assert_eq!(display.last().copied(), Some("targets"));
        assert!(display.begin(&"pair idle"));
        assert_eq!(display.last(), None);
        assert!(display.begin(&"pair idle"));
        assert!(display.begin(&"targets"));
        display.complete("targets");
        assert!(!display.begin(&"targets"));
    }
}
