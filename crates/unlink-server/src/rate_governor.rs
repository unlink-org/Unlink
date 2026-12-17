//! Keeps the video from running ahead of what the network and the headset can take.
//!
//! Pictures cannot be skipped once they are on the socket, so when the stream is faster than
//! the link the delay only grows (seconds, in the worst case). The two signals are Echo round
//! trips (an Echo queues behind the video on the same connection, so a round trip well above the
//! lowest one seen is the queue in front of it) and blocked writes. Either cuts the share of the
//! requested bit rate the driver may use, quickly; it climbs back slowly while things are calm.
//! Pure: time is passed in. Verification: unit tests only; not yet seen on a headset.

/// Lowest share of the requested bit rate, in percent.
const MIN_PERCENT: f32 = 20.0;
/// A delay above this cuts the rate a little; above `BAD` it halves it.
const DELAY_MS: u32 = 80;
const BAD_DELAY_MS: u32 = 400;
/// A delay below this counts as calm.
const CALM_MS: u32 = 30;
const CUT_COOLDOWN_MS: u64 = 500;
const CLIMB_AFTER_MS: u64 = 4_000;
const CLIMB_EVERY_MS: u64 = 2_000;

#[derive(Debug)]
pub struct RateGovernor {
    percent: f32,
    last_cut_ms: u64,
    last_climb_ms: u64,
}

impl Default for RateGovernor {
    fn default() -> Self {
        Self {
            percent: 100.0,
            last_cut_ms: 0,
            last_climb_ms: 0,
        }
    }
}

impl RateGovernor {
    /// The share of the requested bit rate that may be used, in percent.
    pub fn percent(&self) -> u16 {
        self.percent.round() as u16
    }

    /// An Echo round trip measured `queue_ms` above the quietest one. Returns the new percent
    /// when it changed.
    pub fn on_delay(&mut self, now_ms: u64, queue_ms: u32) -> Option<u16> {
        let before = self.percent();
        if queue_ms >= DELAY_MS {
            if self.cooled(now_ms) {
                self.cut(now_ms, if queue_ms >= BAD_DELAY_MS { 0.5 } else { 0.8 });
            }
        } else if queue_ms < CALM_MS
            && now_ms.saturating_sub(self.last_cut_ms) >= CLIMB_AFTER_MS
            && now_ms.saturating_sub(self.last_climb_ms) >= CLIMB_EVERY_MS
        {
            self.percent = (self.percent + 5.0).min(100.0);
            self.last_climb_ms = now_ms;
        }
        (self.percent() != before).then(|| self.percent())
    }

    /// A write to the headset's socket blocked. Returns the new percent when it changed.
    pub fn on_stall(&mut self, now_ms: u64) -> Option<u16> {
        let before = self.percent();
        if self.cooled(now_ms) {
            self.cut(now_ms, 0.75);
        }
        (self.percent() != before).then(|| self.percent())
    }

    fn cooled(&self, now_ms: u64) -> bool {
        self.last_cut_ms == 0 || now_ms.saturating_sub(self.last_cut_ms) >= CUT_COOLDOWN_MS
    }

    fn cut(&mut self, now_ms: u64, factor: f32) {
        self.percent = (self.percent * factor).max(MIN_PERCENT);
        self.last_cut_ms = now_ms.max(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_growing_delay_cuts_the_rate_in_steps_and_never_below_the_floor() {
        let mut g = RateGovernor::default();
        assert_eq!(g.percent(), 100);
        assert_eq!(g.on_delay(1_000, 120), Some(80));
        assert_eq!(g.on_delay(1_100, 200), None, "within the cooldown");
        assert_eq!(g.on_delay(1_600, 2_000), Some(40), "a huge delay halves it");
        for i in 0..20 {
            g.on_delay(3_000 + i * 600, 3_000);
        }
        assert_eq!(g.percent(), 20);
    }

    #[test]
    fn stalls_cut_and_calm_brings_it_back_slowly() {
        let mut g = RateGovernor::default();
        assert_eq!(g.on_stall(1_000), Some(75));
        assert_eq!(g.on_delay(2_000, 5), None, "too soon after a cut");
        assert_eq!(g.on_delay(5_500, 5), Some(80));
        assert_eq!(g.on_delay(6_000, 5), None, "one step at a time");
        assert_eq!(g.on_delay(7_600, 5), Some(85));
        let mut t = 7_600;
        while g.percent() < 100 {
            t += 2_000;
            g.on_delay(t, 5);
        }
        assert_eq!(g.on_delay(t + 2_000, 5), None);
    }

    #[test]
    fn a_middling_delay_neither_cuts_nor_climbs() {
        let mut g = RateGovernor::default();
        g.on_stall(1_000);
        let held = g.percent();
        for i in 0..10 {
            assert_eq!(g.on_delay(10_000 + i * 3_000, 50), None);
        }
        assert_eq!(g.percent(), held);
    }
}
