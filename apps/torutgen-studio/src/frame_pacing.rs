use std::time::{Duration, Instant};
/// Budget from frame start; rendering/present time is part of the budget, not added to it.
pub(crate) fn deadline(started: Instant, finished: Instant, max_fps: u32) -> Instant {
    if max_fps == 0 {
        return finished;
    }
    (started + Duration::from_secs_f64(1. / max_fps as f64)).max(finished)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_time_does_not_reduce_the_requested_frame_rate() {
        let start = Instant::now();
        let end = start + Duration::from_millis(3);
        assert_eq!(
            deadline(start, end, 60) - start,
            Duration::from_secs_f64(1. / 60.)
        );
        assert_eq!(
            deadline(start, start + Duration::from_millis(40), 60),
            start + Duration::from_millis(40)
        );
        assert_eq!(deadline(start, end, 0), end);
    }
}
