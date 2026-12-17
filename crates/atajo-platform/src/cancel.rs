use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

#[derive(Debug, Default)]
pub struct CancelFlag {
    cancelled: Mutex<bool>,
    signal: Condvar,
}

impl CancelFlag {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        let mut cancelled = self.lock();
        *cancelled = true;
        self.signal.notify_all();
    }

    pub fn reset(&self) {
        *self.lock() = false;
    }

    pub fn is_cancelled(&self) -> bool {
        *self.lock()
    }

    pub fn sleep_interruptible(&self, duration: Duration) -> bool {
        let deadline = Instant::now() + duration;
        let mut cancelled = self.lock();
        loop {
            if *cancelled {
                return true;
            }
            let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
                return false;
            };
            let (guard, _) = self
                .signal
                .wait_timeout(cancelled, remaining)
                .unwrap_or_else(|err| err.into_inner());
            cancelled = guard;
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, bool> {
        self.cancelled.lock().unwrap_or_else(|err| err.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn sleep_returns_false_after_full_duration() {
        let flag = CancelFlag::new();
        let started = Instant::now();
        assert!(!flag.sleep_interruptible(Duration::from_millis(30)));
        assert!(started.elapsed() >= Duration::from_millis(25));
    }

    #[test]
    fn cancel_wakes_a_sleeping_wait() {
        let flag = Arc::new(CancelFlag::new());
        let waker = flag.clone();
        let handle = thread::spawn(move || waker.sleep_interruptible(Duration::from_secs(30)));
        thread::sleep(Duration::from_millis(30));
        flag.cancel();
        assert!(handle.join().unwrap());
    }

    #[test]
    fn reset_clears_the_flag() {
        let flag = CancelFlag::new();
        flag.cancel();
        assert!(flag.is_cancelled());
        flag.reset();
        assert!(!flag.is_cancelled());
    }
}
