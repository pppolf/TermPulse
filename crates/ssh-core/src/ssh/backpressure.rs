use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use tokio::sync::Notify;

/// Tunable output coalescing and high/low watermark backpressure parameters.
#[derive(Debug, Clone, Copy)]
pub struct BackpressureConfig {
    /// Maximum wait before flushing buffered PTY bytes to the frontend.
    pub flush_interval_ms: u64,
    /// Maximum bytes coalesced into a single output event.
    pub max_batch_bytes: usize,
    /// Pause reading from SSH PTY channel when unacked bytes reach this threshold.
    pub high_watermark_bytes: usize,
    /// Resume reading once unacked bytes fall at or below this threshold.
    pub low_watermark_bytes: usize,
}

impl Default for BackpressureConfig {
    fn default() -> Self {
        Self {
            flush_interval_ms: 16,
            max_batch_bytes: 32 * 1024,
            high_watermark_bytes: 256 * 1024,
            low_watermark_bytes: 64 * 1024,
        }
    }
}

/// Tracks unacknowledged output bytes and enforces high/low watermark backpressure
/// with explicit hysteresis (`paused` engages at `>= high_watermark` and releases at `<= low_watermark`).
#[derive(Debug)]
pub struct FlowController {
    config: BackpressureConfig,
    unacked_bytes: AtomicUsize,
    paused: AtomicBool,
    closed: AtomicBool,
    resume_notify: Notify,
}

impl FlowController {
    pub fn new(config: BackpressureConfig) -> Self {
        Self {
            config,
            unacked_bytes: AtomicUsize::new(0),
            paused: AtomicBool::new(false),
            closed: AtomicBool::new(false),
            resume_notify: Notify::new(),
        }
    }

    pub fn config(&self) -> BackpressureConfig {
        self.config
    }

    pub fn unacked_bytes(&self) -> usize {
        self.unacked_bytes.load(Ordering::Acquire)
    }

    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub fn record_sent(&self, bytes: usize) {
        let prev = self.unacked_bytes.fetch_add(bytes, Ordering::AcqRel);
        if prev.saturating_add(bytes) >= self.config.high_watermark_bytes {
            self.paused.store(true, Ordering::Release);
        }
    }

    /// Called by the frontend once `xterm.write(chunk, cb)` completes.
    pub fn ack(&self, bytes: usize) {
        let mut current = self.unacked_bytes.load(Ordering::Acquire);
        loop {
            let next = current.saturating_sub(bytes);
            match self.unacked_bytes.compare_exchange_weak(
                current,
                next,
                Ordering::AcqRel,
                Ordering::Acquire,
            ) {
                Ok(_) => {
                    if next <= self.config.low_watermark_bytes
                        && self.paused.swap(false, Ordering::AcqRel)
                    {
                        self.resume_notify.notify_waiters();
                    }
                    break;
                }
                Err(observed) => current = observed,
            }
        }
    }

    pub fn close(&self) {
        self.closed.store(true, Ordering::Release);
        self.paused.store(false, Ordering::Release);
        self.resume_notify.notify_waiters();
    }

    /// Suspends the PTY reader while backpressure hysteresis is engaged,
    /// resuming once unacked bytes drain to or below the low watermark (or session closes).
    pub async fn wait_if_paused(&self) {
        loop {
            if self.closed.load(Ordering::Acquire) || !self.paused.load(Ordering::Acquire) {
                return;
            }
            let notified = self.resume_notify.notified();
            if self.closed.load(Ordering::Acquire) || !self.paused.load(Ordering::Acquire) {
                return;
            }
            notified.await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    #[tokio::test]
    async fn pauses_at_high_watermark_and_resumes_at_low_watermark() {
        let ctrl = Arc::new(FlowController::new(BackpressureConfig {
            flush_interval_ms: 16,
            max_batch_bytes: 1024,
            high_watermark_bytes: 4096,
            low_watermark_bytes: 1024,
        }));

        ctrl.record_sent(4096);
        assert_eq!(ctrl.unacked_bytes(), 4096);

        let waiter_ctrl = Arc::clone(&ctrl);
        let waiter = tokio::spawn(async move {
            waiter_ctrl.wait_if_paused().await;
        });

        // Partial ack above low watermark must stay paused
        ctrl.ack(2048);
        assert_eq!(ctrl.unacked_bytes(), 2048);
        tokio::time::sleep(Duration::from_millis(30)).await;
        assert!(!waiter.is_finished());

        // Ack down to low watermark must resume waiter promptly
        ctrl.ack(1024);
        assert_eq!(ctrl.unacked_bytes(), 1024);
        tokio::time::timeout(Duration::from_millis(200), waiter)
            .await
            .expect("waiter should resume")
            .expect("waiter task ok");
    }

    #[test]
    fn ack_saturates_at_zero() {
        let ctrl = FlowController::new(BackpressureConfig::default());
        ctrl.record_sent(100);
        ctrl.ack(500);
        assert_eq!(ctrl.unacked_bytes(), 0);
    }
}
