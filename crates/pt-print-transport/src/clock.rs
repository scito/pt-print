// SPDX-License-Identifier: GPL-3.0-only
//! Injectable time source (NFR-14): status polling and timeouts never wait for real in tests.

use std::time::{Duration, Instant};

/// Source of time for polling and timeouts.
pub trait Clock {
    /// Time elapsed since an arbitrary, fixed starting point.
    fn now(&self) -> Duration;
    /// Waits for `duration`.
    fn sleep(&self, duration: Duration);
}

/// The real clock.
#[derive(Debug, Clone, Copy)]
pub struct SystemClock {
    start: Instant,
}

impl SystemClock {
    /// Creates a clock starting now.
    pub fn new() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Default for SystemClock {
    fn default() -> Self {
        Self::new()
    }
}

impl Clock for SystemClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn sleep(&self, duration: Duration) {
        std::thread::sleep(duration);
    }
}

/// A clock that only advances when told to; [`Clock::sleep`] advances it instantly.
///
/// Clones share the same time, so a test can keep one clone and hand another to the code under
/// test.
#[cfg(any(test, feature = "testing"))]
#[derive(Debug, Clone, Default)]
pub struct MockClock {
    now: std::rc::Rc<std::cell::Cell<Duration>>,
}

#[cfg(any(test, feature = "testing"))]
impl MockClock {
    /// Creates a clock at time zero.
    pub fn new() -> Self {
        Self::default()
    }

    /// Advances the clock.
    pub fn advance(&self, duration: Duration) {
        self.now.set(self.now.get() + duration);
    }
}

#[cfg(any(test, feature = "testing"))]
impl Clock for MockClock {
    fn now(&self) -> Duration {
        self.now.get()
    }

    fn sleep(&self, duration: Duration) {
        self.advance(duration);
    }
}
